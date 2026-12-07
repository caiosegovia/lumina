# Avaliação de produto, regras de negócio e desenvolvimento

Base: tag `v0.30.0-beta.1`. Esta análise distingue comportamento visto no navegador, leitura de código e hipóteses que exigem homologação desktop. A preferência por mapear primeiro foi fornecida nesta conversa e prevalece sobre roadmaps anteriores.

## 1. Produto e adequação

A promessa de reunir memórias dispersas, preservar originais e explicar a evidência de proteção é coerente com o problema. O diferencial mais importante para Caio é a confiança operacional: saber o que existe, o que já foi copiado, de onde veio e o que ainda depende de uma decisão.

O produto implementado resolve principalmente a importação de uma pasta para uma biblioteca previamente configurada. Ele também oferece busca, navegação, curadoria, descoberta, álbuns e acompanhamento. O produto desejado começa antes: um inventário transversal de fontes, incluindo as que estão offline, para planejar uma consolidação de aproximadamente 1 TB.

Há uma tensão entre três conceitos hoje muito próximos na interface: importar arquivos, decidir qual versão é preferida e liberar espaço nas fontes. Eles precisam de resultados e permissões distintos. A deduplicação de conteúdo no destino pode funcionar sem qualquer exclusão da origem; escolher uma favorita não significa rejeitar as alternativas.

| Necessidade de Caio | Implementação observada | Avaliação |
| --- | --- | --- |
| Centralizar fotos e vídeos sem alterar fontes | `engine.rs`, `storage.rs`, `backup.rs` | Boa base, com hash de conteúdo e temporários |
| Pastas por ano/mês e nomes preservados | Pipeline e tratamento de colisões | Compatível; manter a regra e explicitar datas incertas |
| Mapear todas as fontes antes de copiar | `sources`, `source_inventory`, análise e jobs existem | Parcial: não há um plano transversal com UX própria; setup exige mestre/réplica |
| Usar apenas um disco | Duas pastas obrigatórias, inclusive no startup | Desalinhado: a segunda pasta não deve ser requisito para inventariar |
| Duplicatas exatas | SHA-256, ativo único e ocorrências | Implementado; comunicar que cópias físicas de origem continuam existindo |
| Melhor versão de fotos editadas/recomprimidas | dHash, traços visuais e bursts para fotos/RAW | Parcial e heurístico; não equivale a um comparador universal de versões |
| Melhor versão de vídeos | Reprodução e inventário técnico | Falta um fluxo específico de equivalência e recomendação entre versões |
| Google Fotos | Pastas locais; nenhuma integração Takeout/OAuth dedicada encontrada | Lacuna funcional; ver comparação no plano |
| Saber o próximo passo | Jobs, mensagens e buckets de estado | Melhorou nas versões recentes, mas permanece fragmentado entre telas |
| Retomar após interrupção | SQLite, leases, filas e watchdog | Infraestrutura existente; exige homologação longa e com dispositivos reais |
| Restaurar o acervo a partir da proteção | Snapshot e manifesto existem | Restauração guiada/verificador independente não comprovados no fluxo atual |

## 2. Arquitetura implementada

O aplicativo desktop usa React 18/TypeScript em Tauri 2, com comandos Rust e SQLite local. ExifTool extrai metadados, FFmpeg/FFprobe processam e identificam mídias. Os executáveis vêm no repositório por Git LFS e no pacote da aplicação. A WebView recebe previews e conteúdo por protocolos próprios, em vez de depender de upload.

Fluxo principal: seleção de pasta → inventário/validação/metadados → comparação por conteúdo → revisão do lote → cópia temporária com hash → promoção no mestre → trabalho de réplica → catálogo/manifesto. Há trabalho separado para previews e enriquecimento técnico.

O catálogo fica em `<mestre>/.lumina/catalog.sqlite`; cache, temporários e relatórios ficam no espaço gerenciado. `library.rs` mantém um lock de instância; SQLite usa WAL, foreign keys e timeout. Há índices, agregados, migrações, invalidação de snapshots e testes de catálogo grande. Isso é um ponto forte e deve ser preservado.

No frontend, `api.ts` concentra o acesso IPC e fallbacks demonstrativos. `App.tsx` reúne setup, shell, dashboard, fontes, álbuns, duplicatas, proteção e wizard; `Gallery.tsx` ainda concentra muitos comportamentos. A extração de `MediaViewer`, `GallerySearch`, `TechnicalFailures` e utilitários de transformações é um avanço real.

### Pontos fortes de engenharia

- SHA-256 e confirmação do temporário antes de promover uma cópia; tratamento de nome igual com conteúdo diferente.
- Conteúdo único em `assets`, proveniência em `occurrences`, decisões separadas e proteção das candidaturas.
- Fila durável, controles de pausa/cancelamento, recuperação de processamento e limites de subprocessos.
- Vídeo por intervalos limitados, limite de resposta de protocolo e previews derivados.
- CSP e permissões Tauri relativamente restritas; invocação de ferramentas sem shell.
- Registros locais e exportação de diagnóstico com sanitização e testes de privacidade.
- Testes de unidade e integração com cenários de integridade, catálogo, concorrência e processos.

### Limitações estruturais

- Muitos comandos, consultas e regras se acumulam em `lib.rs`, `engine.rs` e componentes extensos. Mudanças de estado atravessam banco, manager, API, labels e wizard.
- Estados persistidos são majoritariamente strings. Há enum em `pipeline.rs`, mas os contratos de frontend e múltiplos dicionários de rótulos continuam permitindo divergência.
- CSS em camadas históricas, com overrides em `design-system.css` e `frontend-review.css`; consertos sistêmicos ficam difíceis de rastrear.
- Virtualização limita o DOM, mas `Gallery.tsx:156` acumula todas as páginas em `assets`; memória de dados não é limitada pelo tamanho do viewport.
- Em `discovery.rs:678`, a leitura de todos os itens e a montagem de mapas/fingerprints continuam proporcionais ao catálogo quando não há snapshot. Cache evita repetir custo, mas não elimina o pico inicial.
- Os testes atuais não provam, sozinhos, comportamento de 1 TB, todos os codecs dos dispositivos de Caio, distribuição assinada ou restauração real.

## 3. Regras de negócio existentes

| Regra | Evidência | Julgamento |
| --- | --- | --- |
| Não editar, mover ou excluir originais da fonte | Caminhos de leitura e cópia; testes de preservação | Central e bem orientada; continuar como gate |
| Uma mídia consolidada por hash exato | `assets.hash UNIQUE`, pipeline de deduplicação | Adequada para igualdade binária; não usar para apagar versões |
| Preservar proveniência de múltiplas fontes | `occurrences`, identidade de volume, inventário | Correto; mostrar origem, última observação e disponibilidade |
| Promover só após verificação | `storage.rs` e testes | Adequada; incluir recuperação entre filesystem e commit |
| Não sobrescrever conteúdo distinto | Destinos seguros e verificação de colisão | Adequada; incluir teste de corrida/conflito externo quando houver mudança |
| Protegido depende de réplica local verificada | `protect_job`, `backup_entries` | Correto como evidência local, mas não prova disco independente ou upload remoto |
| Manter/revisar prevalece sobre candidatura | `duplicates.rs:create_plan` na 0.30 | Implementado e testado; problema da 0.24 não permanece aqui |
| Plano de limpeza não exclui arquivos | Exportação de simulação | Preservar; o nome pode ser mais claro para reduzir receio |
| Favoritos, tags, álbuns e curadoria não editam mídia | Relações e ações no catálogo | Adequado; desfazer deve corresponder à ação que a UI anuncia |
| Data EXIF sem offset não deve virar UTC artificial | Parser de metadados e testes | Boa intenção; correção manual e agrupamento precisam de contrato uniforme |
| Falha de preview não invalida mídia preservável | Suporte por formato e estados distintos | Adequado; comunicação deve diferenciar limitação de corrupção |

## 4. Achados priorizados da 0.30

P1: tratar antes de ampliar uso com acervo importante. P2: corrigir na próxima evolução. P3: manutenção planejada. Não foi demonstrada perda de originais nesta revisão.

### R01 — P1 — migração pode conflitar com a réplica ou outra biblioteca

**Leitura estática, alta confiança.** `library.rs:82` rejeita sobreposição do novo mestre com o mestre antigo, mas não compara o destino com `cfg.backup_path`. Em `lib.rs:228`, o lock do novo mestre só é adquirido depois que `migrate_master` copia e grava o snapshot. `catalog.rs:615` promove o snapshot substituindo o destino.

**Cenário:** escolher a pasta da réplica como novo mestre, ou um destino que já contenha uma biblioteca ativa. O fluxo pode escrever/copiar antes de rejeitar o conflito e pode deixar mestre e réplica sobrepostos. Não executei esse cenário em bibliotecas reais.

**Proposta:** pré-validação completa antes de qualquer escrita; reservar e bloquear o destino antes da cópia; rejeitar catálogo existente sem fluxo de retomada explícito; journal de migração e troca recuperável de configuração. Aceite: destino conflitante não recebe alterações, falha em cada fase mantém a biblioteca anterior utilizável.

### R02 — P1 — revalidação bem-sucedida não restaura o estado do ativo

**Leitura estática, alta confiança.** Em `engine.rs:1614` (`verify_job`), falha atualiza `backup_entries.state='error'` e `assets.protection_state='error'`. No sucesso posterior, o código atualiza a entrada da réplica e a fila, mas não o estado de `assets`.

**Cenário:** uma verificação falha por indisponibilidade; a mídia volta a estar acessível e passa em nova verificação. O catálogo pode continuar indicando erro para esse ativo, afetando cobertura e elegibilidade de duplicatas.

**Proposta:** transição transacional consistente entre evidência da réplica, ativo, fila e resultado do job. Aceite: falha → correção → revalidação leva a estados coerentes, sem promover itens não verificados.

### R03 — P1 — erro de leitura pode virar ausência confirmada no inventário

**Leitura estática.** `sync.rs:84` descarta erros de `WalkDir` com `filter_map(Result::ok)`; ao final, caminhos não vistos são marcados como ausentes. O inventário de `engine.rs:647` também descarta erros de enumeração.

**Cenário:** uma subpasta antes catalogada fica inacessível ou o disco falha durante a enumeração. Uma varredura incompleta pode concluir e classificar itens como ausentes. Isso não apaga os arquivos, mas quebra a confiança no mapa e nas ocorrências ativas.

**Proposta:** registrar erros de diretório e cobertura por execução; diferenciar “ausente confirmado”, “não observado” e “não foi possível ler”; só reconciliar ausência nas regiões percorridas com sucesso. Aceite: pasta inacessível gera inventário parcial e nunca ausência conclusiva nessa região.

### R04 — P1 — saúde global é uma mensagem fixa

**Confirmado no navegador e no código.** `App.tsx:230` exibe “Biblioteca saudável” sem consultar a saúde. A própria tela Proteção demonstrativa mostra “Requer atenção”.

**Proposta:** uma fonte de verdade para saúde, com estado desconhecido, carregando, atenção e erro; incluir quando foi consultada. Catálogo íntegro, cópia concluída e proteção são indicadores distintos.

### R05 — P2 — falha inicial pode ficar como carregamento infinito

**Dashboard reproduzido por falha sintética de API, sem filesystem.** `App.tsx:528` retorna spinner antes de apresentar o erro quando não há snapshot. A rejeição inicial de `Promise.all` no startup (`App.tsx:108`) também não tem recuperação local explícita.

Aceite: falha inicial mostra explicação e tentar novamente; snapshot antigo pode permanecer visível com aviso. Captura: `evidence/14-dashboard-error.png`.

### R06 — P2 — espera do wizard continua após fechamento

**Leitura estática.** `ImportWizard`, `App.tsx:1385`, usa `for (;;)` com polling e sem sinal de desmontagem. Fechar o diálogo não encerra a espera da UI; o job pode continuar, o que é desejável, mas o observador da tela também continua.

**Proposta:** manter o trabalho no manager e cancelar a assinatura/polling do componente ao sair; consolidar observação de jobs para todas as telas. Aceite: fechar/reabrir durante análise não multiplica consultas nem causa atualizações em componentes desmontados.

### R07 — P2 — modais sem comportamento completo de teclado

**Reproduzido na importação.** Escape não fecha; não há papel `dialog` nesse modal; Tab alcança a navegação de fundo. Há diálogos melhores em outros fluxos, mas o comportamento não é uniforme. Ver review frontend.

### R08 — P2 — data manual assume implicitamente o fuso do computador

**Conversão reproduzida.** `Gallery.tsx:736` transforma `datetime-local` em ISO UTC. Em São Paulo, `2020-01-02T23:30` vira `2020-01-03T02:30:00.000Z`. São o mesmo instante se o horário digitado for de São Paulo; isso não demonstra alteração indevida do instante. O problema é a ausência de escolha de fuso e o uso de prefixos de string para agrupar datas, misturando dia UTC e horário local.

**Proposta:** preservar valor de calendário, offset conhecido e proveniência separadamente; correção manual deve declarar a interpretação. Aceite com datas próximas à meia-noite, viagens e câmera sem offset; dia mostrado e agrupamento coerentes.

### R09 — P2 — tags em uma ação visual geram várias operações independentes

**Leitura estática.** O modal de tags faz `Promise.all(names.map(api.applyTag))`; cada comando registra sua ação de reversão. Uma falha parcial pode deixar algumas tags aplicadas; “Desfazer” reverte a última ação registrada, não necessariamente todas as tags daquele clique.

**Proposta:** comando de lote com transação e identificador único da ação. Aceite: duas tags aplicadas a um lote são revertidas juntas ou a UI declara a granularidade explicitamente.

### R10 — P2 — pessoas têm instrução sem ação disponível na galeria

**Leitura de fluxo.** Álbuns oferece cadastro e instrui selecionar mídias na galeria para associar pessoas. `assignPerson` existe em `api.ts:92` e no backend, mas não há chamada dele nos componentes da tag analisada.

**Proposta:** completar a associação manual ou retirar a instrução até haver uma jornada válida. Não confundir com reconhecimento automático de rosto.

### R11 — P2 — limite visual não limita todos os dados em memória

**Risco identificado no código, não benchmark de falha.** Páginas da galeria são acumuladas em um array; Descobrir lê conjuntos completos antes de derivar alguns grupos. Um acervo de 1 TB pode conter poucos vídeos grandes ou centenas de milhares de fotos: bytes não bastam para estimar desempenho.

**Proposta:** janela de páginas, cursores recuperáveis e consultas agregadas/paginadas para descoberta. Medir pico e estabilização da árvore inteira; não anunciar capacidade só com teste SQLite.

### R12 — P2 — auditoria atual de dependências impede o gate declarado

`npm audit` em 07/11/2026 reportou cinco pacotes, três de severidade alta e dois moderados: Vite, Vitest, `@vitest/mocker`, `source-map-js` e `undici`. `npm audit --omit=dev` reportou zero. Os alertas estão na cadeia de desenvolvimento/teste; não comprovam exploração do executável instalado. Evidência: `evidence/npm-audit-summary.json`.

**Proposta:** atualizar de forma controlada após aprovação, examinar aplicabilidade e repetir os gates. Não executar `npm audit fix` indiscriminadamente. O registro de zero alertas em outubro não é evidência de zero alertas em novembro.

### R13 — P2 — branch padrão e publicação estão divergentes

A versão publicada está em uma tag/linha de desenvolvimento posterior à branch padrão. Um clone comum começa numa versão antiga e pode produzir auditoria, build ou correção sobre a referência errada.

**Proposta:** reconciliar a linha de release em PR próprio e definir uma fonte única de versão. Não fazer merge nem reescrever histórico sem aprovação. CI, documentação e instaladores devem registrar o SHA.

## 5. Conclusão técnica

Não recomendo reescrever o aplicativo nem trocar Tauri/Rust/SQLite. Recomendo corrigir os contratos de segurança e tornar o percurso explícito, aproveitando o que já funciona. A distância até o uso confiável está menos na ausência de componentes e mais na ligação entre inventário, intenção do usuário, evidências e estados.

O review não equivale à homologação de um acervo pessoal de 1 TB. Não foram abertos o perfil real do Lumina, os arquivos pessoais nem a conta Google de Caio; as verificações do navegador usam dados demonstrativos e as suítes usam seus próprios fixtures.
