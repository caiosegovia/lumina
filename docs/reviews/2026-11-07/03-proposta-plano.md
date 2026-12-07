# Proposta de evolução e plano de execução

**Status: proposta, aguardando aprovação.** Não é autorização de desenvolvimento, exclusão, conexão com contas ou publicação. A implementação deve partir da linha equivalente à 0.30, após resolver a divergência de referência com a main.

## 1. Resultado desejado

Caio conecta e cadastra suas fontes, obtém um mapa persistente do acervo e identifica o que ainda não foi analisado. Depois compara cópias/versões, escolhe um plano e centraliza com verificação. Pode começar com um único disco e adicionar uma proteção independente depois. Cada etapa diz o que aconteceu, o que foi verificado e qual decisão falta.

Princípio: **mapear não copia; preferir não exclui; copiar não comprova backup independente**.

## 2. Jornada proposta, passo a passo

| Passo | O que Caio faz | O que o sistema faz | Resultado visível |
| --- | --- | --- | --- |
| 1. Mapear fontes | Cadastra cartões, pastas, HDs e exportações do Google | Registra identidade, tipo e política; inventário progressivo somente leitura | Fontes conhecidas, conectadas/offline, bytes, cobertura e erros |
| 2. Confirmar conteúdo | Pede análise das fontes disponíveis | Hash em segundo plano e metadados progressivos, com limites e retomada | Separação entre estimativa e igualdade confirmada; fontes ainda pendentes |
| 3. Revisar cópias e versões | Confere grupos e recomendações | Separa cópia binária de versão parecida; mostra proveniência e evidências | Decisões persistidas: manter, preferir, revisar; nenhum arquivo removido |
| 4. Planejar centralização | Escolhe destino e lotes | Calcula espaço, layout ano/mês, colisões e itens offline | Simulação revisável com bytes novos confirmados e pendências |
| 5. Copiar e conferir | Aprova o lote | Revalida fonte, copia temporário, verifica SHA-256, promove e registra | Total copiado, duplicatas reaproveitadas, falhas e próxima ação |
| 6. Proteger | Configura outro destino quando houver | Replica e verifica; gera manifesto/snapshot; permite teste de recuperação | Cópia local verificada com data e localização; independência do disco explícita |
| 7. Encerrar a fonte | Escolhe política para cada fonte | Gera checklist/plano de liberação conforme evidências | Nesta entrega: relatório apenas; limpeza executável depende de escopo futuro |

Não é necessário conectar todas as fontes simultaneamente. O mapa permanece disponível offline, com a data da última observação. Uma decisão dependente de uma fonte indisponível fica pendente; o produto não apresenta certeza global com análise parcial.

## 3. Informação e navegação

A nova entrada principal será **Meu acervo**, com um passo atual, fontes analisadas e uma ação recomendada. Preservar os destinos existentes; agrupar visualmente sem remover fluxos já homologados:

- **Organizar:** mapa de fontes, plano de centralização e decisões.
- **Explorar:** biblioteca, álbuns e descoberta.
- **Acompanhar:** atividades e proteção.

Na primeira entrega, é suficiente realçar Fontes/Mapa e acrescentar orientação contextual. Não redesenhar toda a navegação de uma vez. Manutenção de previews, diagnósticos e migração física entram em uma área de ferramentas, sem competir com a ação principal.

## 4. Regras propostas

### Identidade, cópias e versões

1. **Igualdade exata:** mesmo SHA-256 significa mesmo conteúdo de mídia. Um arquivo no mestre pode representar várias ocorrências; nomes, paths e metadados de proveniência continuam preservados.
2. **Mesmo nome não prova igualdade.** Diferentes bytes geram arquivos distintos; colisão recebe sufixo determinístico curto, sem sobrescrever.
3. **Versão semelhante:** edição, compressão ou exportação pode alterar bytes. O sistema sugere relação, não mescla automaticamente.
4. **Preferência editorial:** o usuário escolhe a versão preferida para navegar/usar. Isso não troca silenciosamente o arquivo de preservação e não apaga alternativas.
5. **Recomendação explicável:** mostrar resolução, duração, codec/bitrate, origem, metadados e sinais de qualidade quando comparáveis. Tamanho maior não implica qualidade melhor. Guardar algoritmo/versão, critérios e confirmação. Evitar porcentagem tratada como probabilidade sem calibração.
6. **Vídeos:** só sugerir equivalência com evidência suficiente, considerando duração e amostras de quadros, além de parâmetros técnicos. Não truncar clipes distintos de um drone/óculos por simples proximidade temporal.
7. **Arquivos associados:** manter relação de RAW+JPEG, Live Photo/Motion Photo, XMP, JSON Takeout e arquivos auxiliares relevantes. Não são automaticamente duplicatas entre si. Definir pares com fixtures antes de prometer suporte.

### Tempo e organização física

- Layout: `Acervo/AAAA/MM/nome-original.ext`; `Sem-data` para ausência real de data confiável. Não inventar uma captura a partir da data do download.
- Datas têm valor de calendário, offset quando conhecido, fonte e correções do usuário. Preservar evidência original e permitir desfazer.
- Preferência e álbum não devem mover a mídia física. Uma correção de data não reorganiza pastas automaticamente; oferecer plano específico de reorganização quando necessário.
- Nomes longos, caracteres Windows, diferenças só de maiúsculas, paths UNC e colisões precisam de regra determinística e rastreável.

### Um disco e proteção

- Permitir inventário e consolidação sem pasta de réplica. Não pedir para escolher uma segunda pasta artificialmente.
- Mostrar estados separados de **conteúdo no mestre**, **cópia verificada**, **dispositivo independente** e **data da última conferência**.
- Uma segunda pasta no mesmo dispositivo pode ser uma cópia verificada, mas não proteção contra perda daquele dispositivo. Partições diferentes não comprovam independência física.
- Nuvem com upload não acompanhado fica como estado desconhecido; Google Fotos como fonte não deve ser mostrado como destino de backup do Lumina.
- Enquanto só existe um disco, preservar cópias das fontes por padrão e impedir recomendação de liberação baseada apenas na centralização. As políticas por fonte são registradas; remoção executável não está incluída.

### Duplicatas e liberação de espaço

- Decisões de manter/revisar prevalecem sobre candidaturas, como já faz a 0.30.
- Contagem de “espaço potencial” deve explicitar quais ocorrências são físicas, atuais e verificadas. Não somar pastas sincronizadas como cópias independentes sem evidência.
- Antes de qualquer limpeza futura: fonte reconectada, hash atual confirmado, cópia central e política de proteção atendidas, simulação aprovada, recuperação/quarentena definida. Cartão, HD e Google Fotos têm políticas distintas.
- Não incluir exclusão automática, exclusão remota ou formatação de cartão no primeiro ciclo.

## 5. Modelo de estados

Separar o que hoje acaba misturado no rótulo do job:

| Dimensão | Exemplos de estado | Informação obrigatória |
| --- | --- | --- |
| Execução | Na fila, executando, pausando, pausado, interrompido, cancelado, concluído | Tipo, etapa, último progresso, lease, contadores e possibilidade de ação |
| Dependência | Aguardando decisão, fonte offline, destino offline, sem espaço, retry necessário | Motivo e ação que destrava |
| Conteúdo | Só na fonte, cópia pendente, temporário, mestre verificado | Hash, versão observada e artefato persistido |
| Proteção | Não configurada, pendente, cópia local verificada, desatualizada, falha | Destino, independência conhecida/desconhecida e última verificação |
| Cobertura | Parcial, inventário completo, hash parcial, confirmado | Data, escopo, regiões não lidas e fontes pendentes |

Exemplos de mensagens: “Análise concluída; revise 3 grupos antes de copiar”; “Cópia concluída: 180 itens verificados; 2 com falha”; “Aguardando o HD Fotos Antigas”; “Centralizado neste disco; proteção independente ainda não configurada”. Evitar um único “Concluído” como promessa de todas as etapas.

O backend produz estado, motivo e capacidades; o frontend aplica uma tradução única. O percentual deve identificar se representa a etapa ou um total mensurável. A saúde não é deduzida da ausência de jobs ativos.

## 6. Google Fotos: comparação

| Critério | Google Takeout | Conexão pela conta |
| --- | --- | --- |
| Uso principal proposto | Migração inicial e inventário em lote | Importações pontuais escolhidas pelo usuário |
| Caminho | Solicitar exportação, baixar e mapear arquivos locais | Picker API, autenticação e seleção explícita |
| Cobertura | Exportação dos dados selecionados no Takeout | Conteúdo selecionado e permitido pelas APIs; não presumir acesso irrestrito |
| Metadados | Embutidos mais JSON auxiliar; reconciliar sem escrever no original | Conferir metadados disponíveis e limites da API com amostra |
| Operação offline | Possível após o download | Precisa de rede/autorização durante aquisição |
| Complexidade de produto | Espaço temporário, partes de exportação e associação de sidecars | OAuth, credenciais, permissões, sessões, quotas e manutenção |
| Risco para a jornada | Baixar/descompactar/copiar pode exigir espaço temporário grande | Prometer um espelho completo que a API não oferece |
| Recomendação | **Primeiro caminho para o acervo histórico** | Estudo técnico posterior, sem promessa de sincronização total |

A documentação atual do Google informa que a Library API restringe listagem, busca e recuperação ao conteúdo criado pelo próprio aplicativo e direciona seleção de conteúdo existente à Picker API. Portanto “conectar a conta e varrer toda a biblioteca” não deve constar como capacidade garantida. [Mudanças nas APIs do Google Fotos](https://developers.google.com/photos/support/updates).

O Takeout exporta dados sem removê-los do serviço. Informações adicionais podem vir em JSON separado; os metadados originais presentes na mídia devem ser preservados. [Ajuda oficial de exportação](https://support.google.com/photos/answer/3024190?hl=pt-BR).

Importador Takeout proposto: receber inicialmente uma pasta já extraída; reconhecer partes/fontes; relacionar JSON e mídia por regras conservadoras; preservar álbuns/proveniência quando disponíveis; listar associações ambíguas para revisão; detectar reimportação; não descartar sidecars órfãos. Extração automática de arquivos compactados só entra depois, com limites e validação de caminhos.

## 7. Evolução técnica

Manter Tauri, Rust, React e SQLite. Evoluir em migrações aditivas e por jornadas.

- Aproveitar `sources`, identidade de volume e `source_inventory`; acrescentar execução de inventário, cobertura e observações de erro.
- Permitir que o inventário referencie um conteúdo ainda não consolidado. Não forçar `master_path` fictício em todo item para encaixá-lo em `assets`.
- Separar catálogo operacional do inventário e localização de mídia: o mapa deve abrir mesmo com o disco mestre offline. Implementar uma estratégia única de persistência e snapshots, evitando dois catálogos concorrentes sem autoridade definida.
- Acrescentar plano versionado com itens, decisões, espaço e pré-condições; mudanças de fonte invalidam só o que ficou obsoleto.
- Criar grupos de versões/ativos relacionados com preferências separadas da deduplicação binária.
- Preservar filas e leases; observação de jobs compartilhada no frontend. Limitar janelas de páginas e consultas de descoberta.
- Registrar ação de usuário como unidade transacional reversível, com feedback de resultado e identificador da ação.
- Refatorar componentes e CSS conforme cada fluxo for modificado. Não iniciar uma migração de framework, servidor ou cloud.

## 8. Fases, tarefas, dependências e aceite

As estimativas abaixo são faixas de esforço para uma pessoa familiarizada com a base. Não são compromisso de prazo; o estado do catálogo real e o suporte a formatos podem alterar as faixas. Homologação com Caio e transferências de 1 TB acrescentam tempo de calendário.

### Fase 0 — contrato de produto e referência de release — 2 a 3 dias

1. Confirmar SHA/base e desenhar reconciliação com main em PR próprio, preservando histórico.
2. Aprovar a jornada de mapear primeiro, proteção opcional e políticas por fonte.
3. Fechar vocabulário e matriz de estados/capacidades; escolher um único resultado para cada ação.
4. Revisar os dois desenhos desta pasta com exemplos de fonte offline, duplicata e um disco.
5. Montar plano de amostragem: arquivos dos dispositivos, sidecars, RAW, HEIC, vídeos grandes e erros controlados. Não copiar o acervo real para fixtures públicos.

**Aceite:** documentos e diagramas aprovados, baseline rastreável, escopo explícito e cenários de sucesso/falha acordados. Dependência: aprovação de Caio. Entrega: especificação revisável; ainda sem ampliação de funcionalidades.

### Fase 1 — confiabilidade e clareza do fluxo existente — 4 a 7 dias

1. Tratar R01–R04: pré-validação/lock de migração, restauração consistente após verificação, erro de enumeração e saúde verdadeira.
2. Tratar R05–R09: erro inicial, observers/polling, diálogo acessível, interpretação de datas e unidade das ações em lote.
3. Resolver o fluxo quebrado de associação de pessoas, completando a ação ou ajustando a apresentação.
4. Corrigir tokens de contraste e preservar reflow da 0.30.
5. Revisar dependências com alertas e executar testes/build/auditoria.

**Aceite:** regressões relevantes por achado; teste falha → recuperação; nenhum status de saúde fixo; foco/Tab/Escape válidos; ação de lote revertida como anunciada. Cada PR tem evidências e rollback. Dependência: fase 0; pode ser dividida em patches pequenos.

### Fase 2 — mapear todas as fontes antes de copiar — 5 a 9 dias

1. Projetar migração aditiva de inventário, cobertura e conteúdo não consolidado.
2. Permitir setup com catálogo local e sem réplica obrigatória; biblioteca offline não elimina acesso ao mapa.
3. Implementar cadastro e inventário somente leitura, com retomada por fonte e armazenamento limitado.
4. Apresentar o mapa, última observação, fontes pendentes e somas com nível de confirmação.
5. Proibir marcar ausência definitiva a partir de varredura parcial; identificar fontes repetidas e mudança de letra de unidade.

**Aceite:** cadastrar fontes, mapear em sessões diferentes, fechar/reabrir e comparar sem copiar mídia; nenhum arquivo original alterado; dados offline com contexto; contagens não duplicam fontes sobrepostas. Dependência: fases 0–1.

### Fase 3 — decisões de cópias e versões — 5 a 9 dias

1. Reaproveitar grupos exatos e decisões atuais; explicar contagens físicas/virtuais.
2. Criar relação de versões sem substituir `assets.hash` como identidade de conteúdo.
3. Mostrar motivo da sugestão e comparação lado a lado; confirmar preferência, manter alternativas e desfazer.
4. Validar heurísticas de fotos; delimitar e testar recomendações para vídeos com duração/quadros/metadados.
5. Registrar políticas por fonte, sem executar limpeza.

**Aceite:** JPEG recomprimido não é tratado como cópia binária; RAW+JPEG preservados; clipes distintos não são fundidos; uma sugestão nunca exclui; manter/revisar prevalece; decisões sobrevivem ao reinício. Dependência: inventário da fase 2.

### Fase 4 — plano de consolidação e Takeout — 5 a 9 dias

1. Criar simulação transversal com itens confirmados, offline e decisões pendentes.
2. Calcular capacidade real, reserva, temporários e cenários de um disco; apresentar hipóteses e medição.
3. Planejar layout ano/mês, nomes, colisões e fallback de datas.
4. Criar adaptador de pasta Takeout extraída, preservando JSON, relações e conflitos sem alterar mídia.
5. Executar lotes usando o motor de cópia verificada existente; invalidar plano seletivamente se a fonte mudar.

**Aceite:** reimportação idempotente, nenhuma sobrescrita, cópia conferida e retomada após kill; erro/arquivo offline não encerra lote como sucesso total; sidecar ambíguo não é perdido. Dependência: fases 2–3.

### Fase 5 — proteção, recuperação e homologação — 4 a 7 dias

1. Distinguir cópia local de independência do dispositivo, sem bloquear o modo de um disco.
2. Consolidar evidências de hash, data e destino; teste de restauração a partir de snapshot/manifesto.
3. Validar Windows com dispositivos reais, caminhos longos/UNC, falta de espaço e interrupções.
4. Executar escala, endurance e matriz visual; preparar pacote de teste reproduzível.
5. Homologar com Caio primeiro em amostra, depois em lotes maiores. Publicação/assinatura fica em aprovação própria.

**Aceite:** recuperação demonstrada, zeros de integridade abaixo atendidos, nenhum P1 aberto, resultados e limitações registrados por SHA. Dependência: fases anteriores e destino independente disponível para testar proteção real.

Total indicativo: **25 a 44 dias de esforço**, mais homologação. Primeiro pacote recomendado para aprovação: fases 0 e 1, **6 a 10 dias**, dividido em entregas revisáveis. A pesquisa de conexão direta Google é uma descoberta separada, estimada inicialmente em 1–2 dias, antes de prometer implementação.

## 9. Critérios de qualidade e homologação

| Tema | Cenário | Aceite proposto |
| --- | --- | --- |
| Integridade | Importar e repetir lote; nomes iguais; arquivo alterado durante cópia | Zero originais alterados; zero conteúdo distinto sobrescrito; promoção só após hash válido |
| Recuperação | Kill entre cópia, promoção, commit e réplica | Catálogo íntegro; estado explicável; retomada sem duplicar conteúdo |
| Fontes | Offline, letra diferente, permissão negada, desconexão parcial | Inventário persistente e cobertura parcial verdadeira; ausência não inventada |
| Duplicatas | Exata, edição, recompressão, RAW+JPEG e vídeos parecidos | Igualdade separada de sugestão; decisão humana e reversível |
| Proteção | Um disco, duas partições, segundo disco desconectado e retorno | Sem falsa independência; verificação e estado convergem após recuperação |
| Takeout | Partes repetidas, sidecars ambíguos, mesma mídia em álbuns | Proveniência preservada; conflitos visíveis; reimportação idempotente |
| UX | Usuário novo com três fontes e duplicatas | Concluir mapeamento e explicar o próximo passo sem orientação oral; sem confundir analisar/copiar/excluir |
| Acessibilidade | Claro/escuro, teclado, alto contraste e escala | Contraste adequado; foco visível e contido; controles alcançáveis |
| Escala | 10 mil/100 mil itens e amostra representativa de bytes/formatos | Medir p95, memória da árvore, I/O e estabilização; cumprir NFR vigente ou revisar contrato antes de publicar |
| Privacidade | Diagnóstico e relatórios compartilháveis | Diagnóstico sanitizado; relatórios com paths claramente identificados como dados locais pessoais |

Para aproximadamente 1 TB, medir taxa de leitura/hash/cópia na máquina real e estimar por etapa. O tempo inclui releituras de verificação, não apenas cópia sequencial. Planejar espaço por bytes novos confirmados + catálogo/cache com limites + temporários + reserva; exportação do Takeout e extração podem exigir espaço adicional. Não prometer que 1 TB de conteúdo cabe em qualquer disco vendido como 1 TB.

## 10. Riscos e reversão

- Migrações do catálogo: snapshot prévio consistente, versão de schema explícita e teste de upgrade. Reverter executável não implica que um schema novo seja compatível com o antigo.
- Novas heurísticas: versionar algoritmo, reconstruir derivados e preservar decisões humanas independentes da versão.
- Mudança de estado/UX: introduzir por jornada, manter gate da busca/Atividades/Duplicatas já aceitas e comparar evidências.
- Mudança de paths: bloquear antes de copiar, journal e configuração recuperável; não remover pasta antiga automaticamente.
- Desempenho: execução em lotes, prioridades interativas e limites globais; pausar quando a dependência faltar.
- Google Fotos: API/quotas/políticas verificadas novamente no início do estudo; Takeout continua como caminho de migração inicial.

## 11. Fora do primeiro ciclo

Áudio avulso, compartilhamento multiusuário, reconhecimento automático de rostos, edição de originais, exclusão automática/local/remota, sincronização irrestrita do Google Fotos, integração cloud como garantia de backup e reescrita do stack.

O mapeamento, as decisões e a preservação são o primeiro produto a homologar. Extras de descoberta e analytics só entram depois de a jornada principal ficar compreensível e segura.
