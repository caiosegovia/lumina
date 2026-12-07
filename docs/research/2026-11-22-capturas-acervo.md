# Lumina — capturas, cópia física e organização centralizada

Continuação do desenvolvimento autorizado em 22/11/2026. As validações intermediárias são acompanhamento de progresso. Não representam um novo pedido de autorização para cada módulo.

## Modelo implementado

O catálogo separa conteúdo binário, ocorrência em uma fonte, versão de uma captura, captura e burst. SHA-256 identifica bytes; um vínculo visual/manual não transforma arquivos diferentes em cópias idênticas. O schema 4 introduz capturas, capas, bursts, sinais temporais e snapshots de decisões. A migração mantém os registros antigos e não força uniões incompatíveis com separações explícitas.

Na revisão, a lista continua visível ao lado do detalhe. As filas separam pendentes, cópias exatas, várias versões e bursts. Uma miniatura representa cada versão, com acesso aos seus locais. Aprovação em lote mostra antes o alcance real: capturas, versões, bytes e escolhas anteriores. O lote é atômico, limitado a 200 capturas/500 versões e pode ser desfeito por qualquer participante. Consultas são paginadas em 50 registros.

Capas independem de preservação. Vincular une as versões da captura; separar cria outra captura e registra a correção. Bursts agrupam capturas distintas e garantem uma versão preservada por captura, sem eliminar as demais capturas. Escolhas prévias de exclusão não são promovidas silenciosamente. Relações de capturas em burst exigem desagrupar a sequência antes de alterar os vínculos. A sugestão temporal requer data não estimada, equipamento e proximidade visual; continua pendente de confirmação. A continuidade de 04/12 acrescenta frações de segundo, marcadores específicos e correções persistentes; a homologação com equipamentos reais continua pendente.

## Plano e cópia física

O schema 5 acrescenta destinos por identidade de volume, cópias verificadas, planos/itens duráveis e a área Pessoal/WhatsApp por fonte. Fontes e destinos não podem se conter. Uma pasta de acervo por volume evita contar o mesmo espaço duas vezes.

O preparo considera apenas versões explicitamente preservadas. A montagem percorre páginas, registra cursor e distribui entre destinos conectados conforme espaço livre. A proposta usa área/ano/mês e nome original sanitizado, acrescentando identidade em colisões. A alocação atual escolhe o primeiro disco com capacidade; manter períodos inteiros no mesmo disco ainda não foi otimizado. Itens sem destino ficam bloqueados. O resumo mostra distribuição, novas cópias, itens conhecidos, decisões pendentes e exclusões.

Preparar e cadastrar não copiam arquivos. A interface exige conferir e aprovar o plano. Mudanças na preservação ou área invalidam o plano; tags, favoritos e capas não o invalidam. A execução usa o resolvedor com volume/escopo e handle estável, o motor de cópia verificada já existente, temporário, promoção sem sobrescrever conflitos, mtime e SHA-256 final. Conteúdos exatos reutilizam uma cópia central registrada. Erros isolados deixam os itens independentes continuar. Há pausa, retomada e recuperação de interrupção no próximo início.

O resolvedor de prévias prefere a cópia central registrada, revalida seus bytes e pode recorrer às fontes disponíveis. Alteração ou desconexão não apagam metadados históricos. O worker continua ao trocar de tela. Bandeja, impedimento de suspensão e avisos agrupados foram ligados aos trabalhos duráveis nas continuidades descritas abaixo; a entrega dos avisos pelo Windows ainda precisa de homologação instalada.

## Biblioteca e índices

O schema 6 acrescenta tags hierárquicas, favoritos, álbuns manuais, coleções por filtros, aliases de equipamento e índices de busca. A Biblioteca mostra somente versões preservadas com cópia central registrada, em uma entrada por captura. Outras versões ficam no detalhe; inventário completo e revisão continuam separados.

A busca combina nome/caminho de origem, período, câmera, local textual disponível, presença de GPS, favoritos, álbum e tags subordinadas. Metadados usam colunas normalizadas com índices; texto usa SQLite FTS5 trigram, com busca literal para termos curtos. Arquivos e caminhos das fontes têm índice separado, evitando concatenar milhares de locais em uma única linha. O primeiro nome do conteúdo fica persistido, mesmo se um cartão reutilizar o caminho para novos bytes. Não há varredura de mídias ao digitar uma busca.

Tags, favoritos e álbuns acompanham a captura. Vincular reúne a organização; separar a herda; desfazer restaura o estado anterior. Exceções por versão ainda precisam ser implementadas. Estrelas não fazem parte desse fluxo. Nomes amigáveis de equipamento são configuráveis sem substituir o código bruto; não há tabela DJI automaticamente homologada. Datas/GPS/vídeo mantêm a extração e proveniência da etapa anterior. Correções manuais de data/GPS e conciliação entre versões estão implementadas nas continuidades abaixo. Mapas e viagens ainda precisam ser conectados ao novo modelo.

## Backup e exportação

A tela Proteção e catálogo cria snapshots SQLite consistentes, incluindo dados confirmados no WAL. Cada pacote tem identidade, versão, configuração, hashes SHA-256, um arquivo NDJSON com organização e histórico e instruções legíveis. A exportação é gerada por registros, sem materializar o acervo inteiro em memória. A conferência valida hashes, configuração, identidade e integridade do banco; não substitui o catálogo em uso.

Pacotes são versionados e não sobrescrevem os anteriores. Versões locais permanecem até remoção decidida pelo usuário; a lista mostra as 50 mais recentes. Uma exportação pode ser escrita em pasta externa separada das fontes. Fotos, vídeos, miniaturas e credenciais não entram nesses pacotes. Conferir o catálogo não comprova proteção das mídias. A restauração assistida está implementada conforme descrito abaixo; retenção configurável e backup automático/remoto permanecem em desenvolvimento.

## Conexão e envio ao Google Drive

O usuário informou que ainda não criou a credencial OAuth. Foi implementada a importação do JSON de aplicativo desktop, com validação do tipo e campos. A configuração fica protegida pelo DPAPI do usuário Windows, fora do banco e dos pacotes. O frontend recebe apenas o estado da configuração, sem segredo ou token. Importar a credencial não autoriza a conta.

Para criar a credencial: escolher um projeto no Google Cloud, habilitar a Drive API, configurar consentimento/usuário de teste quando aplicável e criar um cliente **Desktop app**. O login implementado abre o navegador do sistema, usa loopback com porta efêmera, estado e PKCE, conforme a [documentação OAuth desktop do Google](https://developers.google.com/identity/protocols/oauth2/native-app). O escopo `drive.file` atende aos arquivos gerenciados pelo aplicativo; sua diferença em relação ao acesso integral está na [documentação de escopos do Drive](https://developers.google.com/workspace/drive/api/guides/api-specific-auth). Tokens ficam protegidos pelo DPAPI, fora do catálogo e das exportações. Há cancelamento, expiração, renovação e desconexão local, sem remover os arquivos remotos.

O schema 7 acrescenta seleções, itens, pastas e cópias remotas por conta. Preparar uma seleção considera apenas conteúdos preservados e centralizados e não envia arquivos. A execução exige aprovação separada. IDs remotos persistidos antes da criação evitam novas cópias ao repetir uma operação. As pastas comuns mantêm área/período; nenhuma operação substitui ou exclui arquivos remotos existentes.

O transporte usa sessões retomáveis, blocos e consulta da posição reconhecida pelo servidor antes de retomar, conforme o [guia de uploads do Drive](https://developers.google.com/workspace/drive/api/guides/manage-uploads). As URLs de sessão também ficam protegidas fora do banco. A tela separa bytes recebidos de arquivos conferidos. A verificação exige tamanho, identidade, versão remota estável e SHA-256 informado pelo provedor ou calculado pela leitura integral dos bytes remotos. Propriedades personalizadas do Lumina não servem como prova de integridade. Falhas independentes não interrompem os demais arquivos.

A implementação foi exercitada com servidor HTTP local e dados sintéticos: aprovação obrigatória, repetição sem duplicar, perda de resposta com retomada na posição remota, leitura quando falta hash, rejeição de hash divergente e de mudança de versão, troca de conta e migração do schema 6. O servidor de teste configura explicitamente as conexões aceitas como bloqueantes no Windows para receber pedidos fragmentados. Esses testes não homologam a API com uma conta real. A credencial ainda não existe; login e envio reais continuam sem validação. O roteiro de exclusão manual está descrito abaixo. A conexão da conta, a cópia física ou o backup do catálogo, isoladamente, não comprovam proteção suficiente para excluir uma mídia.

## Recuperação das mídias

O schema 8 acrescenta planos e itens de recuperação, além de um índice de observações por conteúdo/fonte. A tela em Proteção permite recuperar todas as cópias remotas conferidas registradas no catálogo, um período ou até 200 conteúdos escolhidos por seleção. O período usa a data conhecida no catálogo e não inclui itens sem data. O filtro de fonte considera também observações históricas, preservando a associação após reutilização de cartões. Consultas e detalhes são paginados em 50 registros. Não há varredura integral da conta Google.

Preparar registra uma proposta durável sem criar mídias ou temporários no destino. O resumo identifica a seleção, a fonte quando aplicável, a pasta, os arquivos e o volume. A execução exige aprovação explícita e a conta correspondente. O destino precisa estar fora das fontes, do acervo cadastrado e da pasta do catálogo; a identidade física do volume é revalidada ao retomar e antes de cada arquivo. Assim, recuperar não substitui arquivos do acervo nem altera automaticamente o destino principal cadastrado.

Downloads usam intervalos `Range` do [método de download de arquivos binários do Drive](https://developers.google.com/workspace/drive/api/guides/manage-downloads), em blocos limitados. Cada bloco completo é sincronizado em disco; um bloco interrompido é solicitado novamente. Retomar consulta o tamanho real do temporário, valida os intervalos respondidos e mantém a aprovação anterior. Antes e depois do download, a identidade e a versão remota devem corresponder ao plano. O SHA-256 integral do temporário precisa coincidir com o catálogo, incluindo o prefixo que já existia antes da retomada. Só então o arquivo é promovido sem sobrescrever; há outra conferência no destino final. O mtime observado é preservado sem editar bytes ou metadados embutidos.

Um arquivo idêntico já no destino é conferido e reutilizado. Se o nome estiver ocupado por outros bytes, o arquivo existente é mantido e a recuperação usa um nome alternativo registrado no resumo. Uma falha isolada deixa arquivos independentes continuar. Pausa, encerramento inesperado e reinício conservam o plano. A interface distingue bytes recebidos de arquivos com conteúdo conferido e mostra conflitos, reutilizações e pendências.

Os testes nativos usam HTTP real contra servidor local e arquivos sintéticos em pastas próprias: recuperação sem fontes nem disco principal disponíveis, aprovação, conflitos, reutilização, interrupção e retomada no bloco correto, temporário alterado, rejeição de temporário que virou hard link para outro arquivo, hash incorreto, intervalo inválido, versão remota modificada, erro independente, arquivo vazio, filtros, conta diferente e migração com rollback. A recuperação real contra o Google ainda depende da credencial OAuth. A recuperação assistida de versões do catálogo e a adoção de um disco recuperado foram conectadas nas continuidades abaixo; os arquivos recuperados ficam acessíveis em pastas comuns.

`npm run test:recovery:ui` exercita o componente React real no Edge com respostas sintéticas, separado dos testes de transporte. A execução aprovada está em `artifacts/recovery-ui/1795378921777-bbac6002-740c-4cf4-9a15-2125a1caa48b/result.json`: aprovação, distinção entre bytes/prova, conflitos, seleção, temas claro/escuro, ausência de violações A/AA detectadas nos estados auditados e largura de 780 px. Isso não equivale a acesso real ao Google ou homologação da UX com o acervo inteiro. Uma correção adicional mantém cores de texto e fundo dos botões sincronizadas ao trocar o tema, evitando perda transitória de contraste nos metadados da Biblioteca.

## Conferência por fonte e roteiro de exclusão manual

O schema 9 adiciona conferências duráveis, uma fila de caminhos e evidências por conteúdo. Na área **Liberar espaço**, a fonte escolhida tem seu escopo e data apresentados explicitamente. O resumo diferencia arquivos conferidos para exclusão manual, falta de cópia física, falta de cópia no Drive, decisões pendentes, arquivos não incluídos, arquivos alterados, novos arquivos sem análise, formatos fora do inventário, links/falhas e caminhos conhecidos que não foram encontrados. As pendências oferecem atalhos para revisão, plano físico e proteção, mantendo a fonte selecionada e sem iniciar essas operações. A enumeração percorre a pasta novamente; não presume que o inventário antigo cobre tudo que existe hoje.

Cada ocorrência conhecida passa por SHA-256 com handle estável. Para conteúdos preservados, o Lumina exige a cópia física registrada, com volume/escopo e SHA-256, e uma nova conferência da cópia remota na conta correspondente. Reutiliza a verificação de tamanho, pasta, identidade, hash e versão estável do módulo Drive. Quando o provedor não informa hash, lê os bytes remotos. Várias cópias idênticas são verificadas individualmente na fonte, compartilhando a evidência física/remota daquela conferência. A fila é persistida no banco e as páginas têm 50 linhas; os arquivos não são carregados todos em memória. Os planos SQLite da próxima tarefa e da paginação foram conferidos para usar índices sem ordenação temporária.

Há pausa e recuperação após interrupção. Retomar reinicia a conferência inteira porque evidências anteriores à pausa podem estar antigas. Até concluir, ou se escolhas, inventário, conta ou cadastro da fonte mudarem, nenhum resultado anterior recebe o estado de conferido para exclusão manual. A desconexão da fonte impede consultar os itens como liberados. Falhas isoladas não impedem o processamento dos demais caminhos.

O pacote exportado tem CSV em português, NDJSON com estados identificáveis e LEIA-ME com resumo, escopo e data. Campos CSV são escapados e protegidos contra interpretação como fórmulas. A exportação verifica tamanho/data/acesso dos arquivos classificados e bloqueia o pacote se detectar alteração; escreve somente numa nova pasta fora das fontes, acervo e catálogo. O LEIA-ME é o marcador de pacote completo, escrito por último. Há acesso explícito à localização pelo Explorador; não há botão, script ou comando de exclusão.

O resultado é uma evidência datada, sem monitoramento permanente dos arquivos: a exportação não repete todos os hashes e pedidos remotos, nem renova a data da conferência. Alterações posteriores exigem nova conferência. **Não incluir no acervo não comprova proteção**; uma redução com bytes diferentes continua separada desse critério, mesmo quando outra versão foi preservada. O relatório não declara um disco inteiro liberado a partir de uma pasta analisada. A confirmação real do Drive segue dependente da credencial e da validação com a conta Google.

## Continuidade ampla: restauração, descoberta, Takeout e ajustes

O pedido de continuar pelo máximo possível foi tratado como um conjunto de frentes conectadas. Os schemas 10 e 11 acrescentam filas de descoberta de pastas, índice dos JSONs do Takeout, campos ajustados manualmente e histórico dos ajustes. As migrações anteriores continuam transacionais; snapshots legados são migrados numa cópia durante a preparação da restauração, sem modificar o pacote original.

### Restauração do catálogo

A tela de Proteção e a entrada sem catálogo permitem preparar um pacote existente e conferir a data, conteúdos, capturas e decisões. Preparar valida os hashes e as relações do banco e cria uma nova geração local, sem trocar o catálogo aberto. A aprovação explícita cria um backup versionado do catálogo atual quando íntegro e registra a troca para a próxima abertura. A troca atômica é apenas da configuração que aponta para o novo banco; o banco anterior, seu WAL, configuração anterior e credenciais são preservados. Não há substituição física de mídias.

A recuperação também está disponível na tela de erro de abertura. Se a configuração atual estiver danificada, a preparação informa que o estado anterior não pôde ser conferido; os arquivos existentes continuam preservados. Uma falha antes/depois da troca do apontador tem recuperação idempotente. Uma preparação alterada depois da aprovação é rejeitada na reabertura e pode ser cancelada para manter o apontador atual. Novas tarefas ficam bloqueadas enquanto houver uma restauração aguardando reabertura.

Roteiros de exclusão restaurados ficam desatualizados. Aprovações de planos pendentes de cópia, envio e recuperação são invalidadas; é necessário preparar novamente. Observações, decisões e comprovantes históricos são preservados, sem serem apresentados como uma conferência recém-realizada. A recuperação não retoma tarefas automaticamente. Adoção de um disco recuperado como novo acervo principal permanece separada dessa função.

### Descoberta de pastas

Ao cadastrar uma fonte, a busca pode começar num disco ou numa pasta. Uma fila SQLite percorre diretórios, contando arquivos dos formatos conhecidos e bytes por pasta, sem hashing, extração técnica ou cadastro automático das mídias. O usuário escolhe uma pasta encontrada para cadastrar; a análise completa continua dependendo de clique explícito. Há paginação, cobertura, falhas, pausa, retomada e identidade de volume.

Links, junções, pastas de sistema conhecidas, dependências de desenvolvimento, catálogo e destinos do acervo não são percorridos. A interface informa esses limites. Pastas ignoradas podem conter material e as contagens por extensão não comprovam que todos os arquivos são mídias saudáveis. Retomar continua a busca; uma nova busca atualiza diretórios já percorridos. A ferramenta não declara o disco inteiro inventariado nem liberado para limpeza.

### Takeout e proveniência

JSONs suplementares são indexados uma vez na enumeração da pasta, com leitura limitada a 2 MiB por arquivo. A associação usa título exato da mídia, mesma pasta e mesma análise, com índice no banco; isso também atende a nomes de JSON truncados quando o `title` continua completo. Não há procura por nome parecido nem varredura de todos os JSONs para cada foto. JSONs inválidos reconhecíveis e registros sem correspondência aparecem no resumo da fonte. JSONs brutos e hashes entram no catálogo/exportação; arquivos originais não são regravados.

`photoTakenTime.timestamp` pode substituir uma estimativa baseada no mtime. Datas embutidas confiáveis são mantidas, com o valor do Takeout separado e alerta quando há uma divergência comparável com fuso conhecido. `creationTime` não vira data de captura. GPS válido pode complementar a ausência de coordenadas; informações embutidas existentes continuam preservadas. Vários JSONs divergentes geram pendência, sem escolher arbitrariamente um deles. Álbuns não são reconstruídos, conforme a decisão do usuário. A entrada é uma pasta Takeout já extraída; não há extração automática de ZIP/RAR nem homologia de todos os padrões de renomeação/numerais.

A [ajuda oficial do Google](https://support.google.com/photos/answer/3024190?hl=en) explica a separação entre metadados embutidos e dados adicionais em JSON. Os exemplos de campos e sufixos foram cotejados com implementações públicas dos próprios autores: [UpdateGoogleTakeoutMetadata](https://github.com/gemafra/UpdateGoogleTakeoutMetadata) e [GooglePhotoMetadataFixer](https://github.com/bryannamd/GooglePhotoMetadataFixer). Esses projetos foram referências de formato; não foram instalados nem executados contra as mídias do usuário.

### Correções de data/GPS e processamento

No detalhe da mídia há formulários para corrigir data e localização somente no catálogo, por conteúdo SHA-256 e suas cópias exatas. Os dados originais têm uma base preservada; os ajustes ficam separados, com revisão otimista, transação e histórico. Restaurar a origem remove o ajuste escolhido. A data preserva fuso explícito ou horário sem fuso conhecido; latitude/longitude são validadas em conjunto. Ações de usar o Takeout apenas preenchem o formulário antes de salvar. Os campos efetivos atualizam os índices da Biblioteca e invalidam planos/roteiros antigos quando necessário. Leituras simultâneas e edições usam a mesma exclusão de metadados para impedir que uma leitura antiga sobrescreva a correção recente.

O seletor de processamento na barra superior persiste Discreto, Equilibrado e Intenso. Reaproveita o controle de recursos existente, com limites de simultaneidade de I/O de 1, 2 e 4, sujeitos à pressão do sistema; Discreto também adiciona pausas curtas entre unidades das filas duráveis. Não há promessa de multiplicar a velocidade por esses números, nem limite configurável de banda de rede. A troca não reinicia a tarefa. Avisos agrupados e conferências periódicas estão conectados na continuidade de manutenção abaixo.

## Verificação

Na continuidade ampla, a execução Rust completa terminou com **245 aprovados, zero falhas e oito optativos ignorados**, incluindo o benchmark legado de 100 mil registros, sem alterar seus limites. Após acrescentar a proteção contra leituras simultâneas de metadados e ajustar a inicialização após falha de restauração, a suíte do novo catálogo foi executada novamente: **84 aprovados e um optativo ignorado**. A suíte frontend final passou com **156 testes em 26 arquivos**. Builds TypeScript/Vite e Windows, formatação e Clippy de todos os targets com `-D warnings` aprovados. A primeira tentativa de compilar Rust enquanto o Vite recriava `dist/` foi descartada e repetida em sequência; o resultado aprovado não depende dessa execução concorrente.

`npm run test:continuation` exercitou a ponte Tauri/WebView2 real em `artifacts/continuation/1795386465249-7d9c0234-20e8-4975-95a6-5b7739104a24/result.json`: descoberta sem cadastrar mídias automaticamente, cadastro explícito da pasta, SHA de duas cópias, JSON Takeout associado por título, data/GPS importados, ajustes manuais com histórico, modo Discreto persistido e restauração aprovada após fechamento/reabertura. A organização posterior ao backup foi revertida, os ajustes incluídos no backup permaneceram e o banco anterior continuou no perfil. As mídias e o JSON sintético mantiveram seus hashes. A auditoria incluiu os formulários de metadados abertos e a preparação da restauração, nos dois temas; nenhuma violação A/AA detectada nessas telas e nenhuma largura excedente a 780 px na tela de ajustes. Zero erros JavaScript e zero operações com o Google.

A regressão final completa pelo aplicativo passou em `artifacts/global-catalog/desktop-1795386479836-9b09d4c7-d6eb-4a8b-9527-f78e35f816e6/result.json`, preservando revisão, comparação sincronizada de fotos/vídeos, burst, aprovação em lote, seis cópias físicas verificadas, Biblioteca, tags hierárquicas, favoritos, álbuns, coleções, exportação e conferência por fonte. As fontes privadas e a configuração legada permaneceram intactas. A credencial OAuth pessoal não foi criada nem acessada; estes testes não são homologação com o Google, com todos os formatos DJI ou com o acervo inteiro do usuário.

Na continuidade do roteiro, a suíte frontend completa passou com **144 testes em 23 arquivos**. Depois dos atalhos de navegação, os **14 testes das duas telas afetadas** passaram, incluindo o novo cenário de encaminhamento das pendências. A suíte nativa do catálogo passou com **71 testes e um optativo ignorado**; o ajuste posterior dos índices foi confirmado no teste específico de paginação/readback/plano SQLite. TypeScript/Vite, executável Windows, formatação, `git diff --check` e Clippy de todos os targets com `-D warnings` aprovados.

O smoke final atualizado passou em `artifacts/global-catalog/desktop-1795383693815-17db90ea-8b3f-46bf-9978-1efa437a4538/result.json`. Além do fluxo anterior, conferiu a fonte pelo aplicativo nativo, exigiu **zero itens classificados para exclusão sem a conta Drive**, exibiu três ocorrências aguardando cópia remota e uma decisão pendente, exportou CSV/NDJSON/LEIA-ME, navegou até Proteção sem iniciar upload e voltou à conferência, preservando o escopo. Auditorias da tela nos dois temas sem violações A/AA detectadas; largura de 780 px sem transbordamento horizontal. Fontes geradas e configuração legada intactas por hash, nenhum erro JavaScript e zero operações com o Google. A evidência positiva de proteção remota, inclusive leitura quando falta hash, é dos testes HTTP locais, não de uma conta real.

### Execução em segundo plano

O aplicativo agora cria uma bandeja nativa com Abrir Lumina e Sair do Lumina, usando a [API de bandeja do Tauri](https://v2.tauri.app/learn/system-tray/). Fechar a janela principal pelo X oculta a janela e mantém os workers. Os mesmos controles aparecem na área global. Se a bandeja não puder ser criada, fechar a janela inicia o encerramento em vez de deixar uma aplicação oculta sem acesso.

Sair solicita cancelamento aos trabalhos e ao login pendente, bloqueia novas submissões e aguarda até 60 segundos pelos workers. As tarefas duráveis preservam o estado de pausa ou são reconhecidas como interrompidas na próxima abertura; reabrir o catálogo não inicia uma análise automaticamente. O encerramento apresenta uma mensagem e impede interações enquanto aguarda. Os workers do modelo legado conservam seu mecanismo de parada.

Um monitor nativo mantém a solicitação `ES_CONTINUOUS | ES_SYSTEM_REQUIRED` na mesma thread enquanto há trabalhos duráveis ativos no catálogo global ou no gerenciador legado, e a libera ao ficar ocioso. Não solicita `ES_DISPLAY_REQUIRED`, permitindo que a tela apague, conforme a [documentação de energia do Windows](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-setthreadexecutionstate). Isso evita suspensão automática; não impede uma suspensão explicitamente solicitada pelo usuário. A interface só informa a prevenção quando a chamada nativa teve sucesso. O controle não cobre operações pontuais fora das filas de trabalho, como uma exportação isolada de catálogo.

Perfis de recursos foram ligados à interface global na continuidade ampla acima. Avisos agrupados e conferências periódicas foram conectados na continuidade de manutenção abaixo. `npm run test:desktop:lifecycle` usa o aplicativo Tauri/WebView2 real, perfil isolado e as cópias privadas de teste para conferir ocultação, trabalho com janela oculta, reabertura, solicitação/liberação de energia e saída explícita. O clique físico no ícone da bandeja requer conferência manual; o teste automatizado aciona os mesmos handlers nativos de mostrar/fechar.

A execução aprovada está em `artifacts/desktop-lifecycle/1795379883370-21a98cc4-bc22-4776-ac0f-862f57913476/result.json`: análise concluída com janela oculta, janela reaberta, solicitação de energia ativa durante trabalho e liberada ao terminar, saída explícita durante nova análise, retorno com estado pausado e sem retomada automática. Nenhum erro JavaScript, nenhuma alteração nas fontes geradas e zero operações de nuvem.

Os testes cobrem migrações com rollback, relações/separações, capa, burst, lote atômico, desfazer, plano aprovado, conflito, alteração de fonte/destino, pausa/retomada, cópia central, busca indexada, hierarquia, coleções, organização após vínculo/separação, nome histórico em cartão reutilizado, snapshots consistentes, exportação, pacote alterado e configuração DPAPI.

O smoke Windows usa a ponte Tauri/WebView2 real, perfil isolado e o conjunto privado de cópias autorizado. Percorre revisão, capas, burst, lote, plano aprovado, cópia em destino de QA, hashes finais, Biblioteca, tags hierárquicas, favoritos, álbuns/coleções, recarga, preview pelo acervo, backup e exportação. As entradas e sementes são conferidas por hash. Resultados e capturas ficam em `artifacts/global-catalog/`; mídias, GPS e caminhos pessoais não são publicados.

Validação desta continuidade:

- Continuação da integração Drive: **48 testes do novo catálogo aprovados**, incluindo OAuth/PKCE, callback fragmentado no Windows, transporte HTTP local, validação de grants, migrações e transferência/conferência. TypeScript sem erros e Clippy em todos os targets com `-D warnings` aprovado. Ainda sem credencial nem homologação com conta Google real.
- Recuperação: **133 testes frontend**, em 21 arquivos, aprovados na suíte completa com dois workers. Após a inclusão da recuperação, os **60 testes do novo catálogo passaram**, incluindo os 12 específicos de recuperação, os cenários de falha e arquivos independentes. A tentativa anterior com paralelismo padrão teve um timeout de 15 segundos no assistente legado do App; esse arquivo também passou isoladamente, sem alterar seu limite.
- Bandeja e encerramento: a suíte frontend passou com **137 testes em 22 arquivos**. A suíte do catálogo passou com **61 testes**, incluindo cancelamento do trabalho/login, rejeição de novas submissões durante a saída e preservação do histórico. O teste nativo adicional de energia confirmou a solicitação ao sistema sem solicitar a tela e sua liberação. Clippy em todos os targets com `-D warnings` aprovado.
- A execução Rust ampla terminou com **198 aprovados, um reprovado por limite de tempo e oito optativos ignorados**. O caso antigo de 100 mil itens passou ao ser repetido isoladamente, sem alterar o limite: p50 5 ms, p95 8 ms na paginação e consultas principais abaixo dos cinco segundos exigidos. Isso indica sensibilidade à carga conjunta; não declarar a execução ampla inteiramente verde nem transferir esse benchmark legado ao novo catálogo.
- **17 verificações da massa e seis integrações nativas optativas** aprovadas, após reexecutar a integração sem compilação concorrente sobre o executável de testes Windows. As 28 entradas geradas e seis sementes foram conferidas por hash.
- Builds TypeScript/Vite e executável Windows, formatação e Clippy de todos os targets com `-D warnings` aprovados. Nenhuma publicação ou instalador gerado.
- A execução visual final em Windows, após integrar recuperação e bandeja, passou em `artifacts/global-catalog/desktop-1795379933468-d575834f-5991-4cf2-9f71-dd576d811d12/result.json`. Confirmou seis cópias físicas com SHA-256, burst preservando capturas, aprovação em lote/plano, Biblioteca com seis entradas centralizadas, tags subordinadas, favoritos, álbuns/coleções, persistência após recarga, prévia pelo acervo, backup e exportação legível. O resumo do backup mostra 13 capturas com conteúdo, sem contar grupos vazios históricos. A conta permaneceu desconectada: recuperação/transferência remota são cobertas pelos testes HTTP locais descritos acima, sem afirmar envio ao Google.
- Auditorias automatizadas da revisão, plano, Biblioteca e proteção sem violações A/AA detectadas nas telas verificadas; Biblioteca e inventário a 780 px sem transbordamento horizontal. Isso não equivale a auditoria completa de acessibilidade. Nenhum erro JavaScript registrado, fontes e configuração legada de teste intactas, zero operações de nuvem e nenhuma exclusão de mídia. Capturas de tela permanecem no mesmo diretório privado.

Não há aceite final da UX nem benchmark do acervo inteiro. O conjunto de teste não homologa câmeras DJI, todos os RAW/codecs ou vídeo integral. As demais frentes autorizadas — evidência visual mais forte para sugestões, comparação temporal automática de vídeos, exceções de organização, mapas/viagens e homologação do Drive — continuam no escopo. Revisão por motivo, aprovação de propostas em lote e conciliação de metadados estão conectadas na continuidade de curadoria abaixo. O roteiro de exclusão implementado cobre conteúdos idênticos protegidos; a retirada de versões diferentes dispensadas pela curadoria continua exigindo distinção explícita da proteção por hash. Takeout, descoberta de pastas, restauração do catálogo e ajustes de data/GPS estão implementados com os limites explicitados nesta continuidade.

## Continuidade: decisões sobre versões e adoção da recuperação

### Proposta explicada e substituição individual

O comparador reúne uma tabela com dimensões, data, equipamento, software, GPS e atributos de vídeo disponíveis, identificando estimativas e campos ausentes. A indicação de maior resolução é uma evidência para conferência visual; não afirma equivalência nem qualidade superior comprovada. Só há proposta de substituição entre imagens decodificadas já vinculadas à mesma captura, com maior resolução na mesma proporção e sem conflito detectado de datas ou perda dos metadados confiáveis considerados. Marcadores reconhecidos de Photoshop/Lightroom e outros editores interrompem essa proposta; RAW/JPEG e vídeos continuam com avaliação própria. A ausência de um marcador não prova ausência de edição.

Primeiro é preciso preservar e centralizar a versão indicada. A outra mantém a escolha anterior nessa etapa, inclusive se ainda estiver pendente. Depois, o usuário confirma visualmente conteúdo, recorte e tratamento e aprova a substituição individual. O comando reavalia a proposta/revisão e calcula novamente o SHA-256 do arquivo no local principal registrado, mantendo o handle estável durante a transação. Não aceita uma cópia encontrada apenas em uma fonte como prova da nova cópia central.

A aprovação muda a decisão da versão anterior e a capa na mesma transação, com snapshot para desfazer e histórico para ambas. As mídias físicas permanecem intactas. Tags, álbuns e favoritos continuam associados à captura. A retirada física da versão anterior ainda exige conferência manual; esse fluxo não acrescenta uma autorização de exclusão por semelhança ao relatório de proteção por hash. A revisão por motivo e a substituição em lote estão conectadas na continuidade de curadoria abaixo; a demonstração de equivalência visual continua dependendo da comparação humana.

### Recuperação adotada como acervo

O schema 12 acrescenta propostas/itens de adoção duráveis, índices de fila/paginação e histórico dos locais anteriores. Em Proteção e catálogo, Recuperações concluídas aparece independentemente do login Google, listando as 20 mais recentes. Cada recuperação oferece as dez propostas recentes. O usuário nomeia o disco, prepara a proposta, confere locais anteriores/novos e aprova separadamente. Somente recuperações concluídas e arquivos com decisão atual de preservar participam; o resumo informa quantos ficaram fora.

A conferência lê novamente todos os arquivos escolhidos e valida SHA-256, tamanho, volume, escopo e estabilidade. Os carimbos de conferência ficam no banco, sem acumular mídias ou a lista inteira em memória. Antes do registro final há nova verificação dos carimbos, caminhos, decisões e locais anteriores. Todos os locais mudam numa única transação depois que a seleção passa. Uma falha mantém o registro anterior inteiro e apresenta a pendência por arquivo. Há pausa, retomada e reconhecimento de interrupção ao abrir; retomar refaz a conferência completa, sem reutilizar uma aprovação antiga como prova dos bytes atuais.

Os arquivos e cadastros dos discos anteriores permanecem. A proposta registra seus locais para consulta; o resumo distingue uma adoção ainda usada de um registro histórico cujos locais mudaram depois. A geração do acervo avança para invalidar conferências e planos anteriores. É necessário produzir uma nova conferência por fonte antes de usar o roteiro de exclusão manual. A adoção não renova provas remotas nem inicia uploads.

Permanece a regra de uma pasta principal por volume: a adoção não redireciona silenciosamente um disco que já tenha outra pasta de acervo. Nesse caso, o usuário precisa recuperar em um destino compatível. Cada conferência é pontual e não garante contra alterações físicas posteriores; a manutenção periódica foi ligada na continuidade abaixo. A restauração de um backup do catálogo invalida propostas de adoção ainda não concluídas, preservando o histórico concluído e os arquivos.

### Validação desta continuidade

Suíte Rust completa: **254 aprovados, zero falhas, oito optativos ignorados**, incluindo os cenários legados de 100 mil registros e análise de dois mil arquivos. Suíte frontend completa: **165 aprovados em 29 arquivos**. TypeScript/Vite, executável Windows e Clippy de todos os targets com `-D warnings` aprovados. Os cenários novos cobrem aprovação, substituição com desfazer, edição/RAW/recorte/capturas distintas, perda de metadados, cópia central alterada ou ausente, revisão desatualizada, adoção sem troca parcial, retomada com nova conferência, conflito de volume/escopo, recuperação incompleta, reinício e migração 11→12 com rollback. O histórico distingue os locais ainda usados dos que foram alterados depois.

`npm run test:version-adoption` passou com a ponte Tauri/WebView2/SQLite real em `artifacts/version-adoption/1795388673953-e4e7086d-7c43-4b87-8a40-a595f3932790/result.json`: duas imagens PNG sintéticas com dimensões diferentes, preservação/centralização prévias, comparação, aprovação da substituição, desfazer e adoção local com a conta Google desconectada. Para esse último trecho, o teste prepara um recibo histórico sintético de recuperação com o aplicativo fechado; não simula uma homologação de download com o Google. Um arquivo alterado bloqueou a adoção inteira, e a retomada passou depois de restaurar seus bytes. Fontes e cópias principais anteriores foram conferidas por hash e permaneceram intactas. Seis auditorias A/AA nos dois temas sem violações detectadas nas telas exercitadas; comparação e adoção sem transbordamento horizontal a 780 px. O primeiro teste expôs um seletor largo com caminho longo; o CSS foi corrigido e o percurso final foi repetido. Zero erros JavaScript e zero operações com o Google.

A regressão anterior completa também passou no executável final: `artifacts/global-catalog/desktop-1795388688845-49ae9c92-a45d-48ae-802d-fbc62383dcd6/result.json`. Preservou inventário global, relações, comparação de fotos/vídeos sincronizada, capturas/bursts, decisões em lote, cópias verificadas, Biblioteca, tags, favoritos, álbuns/coleções, backups e conferência por fonte. A validação de envio/recuperação contra uma conta real continua dependendo da credencial OAuth do aplicativo.

## Continuidade: manutenção periódica e avisos

O schema 13 introduz configurações de manutenção, filas/itens de conferência, recibos locais por conteúdo/local e avisos duráveis por etapa/tentativa. A migração mantém o histórico existente como consultado, evitando disparar avisos de tarefas antigas. Uma retomada com nova falha pode gerar outro aviso; consultar repetidamente a mesma tentativa não gera novos eventos nem avança a sequência dos avisos.

### Integridade do acervo

Em Proteção e catálogo há conferência imediata e configuração para 7, 30 ou 90 dias. A configuração inicial habilita a manutenção local a cada 30 dias; incluir Drive é opcional e começa desabilitado. O agendador nativo funciona com a janela aberta ou na bandeja, consulta oportunidades a cada 30 segundos, aguarda as tarefas globais e legadas e não abre/cria um catálogo por conta própria. Reabertura, encerramento e restauração pendente conservam os limites do mecanismo de execução existente.

O trabalho automático seleciona versões preservadas com cópia principal registrada, disco correto conectado e prazo vencido desde a última leitura bem-sucedida naquele local ou desde a cópia verificada inicial. Não trata uma unidade desconectada como corrupção. Quando não há itens elegíveis, uma nova busca é adiada por uma hora; depois de iniciar um lote, a próxima tentativa automática fica para o dia seguinte, respeitando o prazo por arquivo. Uma conferência pausada, interrompida ou com pendências aguarda intervenção. Uma seleção nova substitui conferências antigas não concluídas, mantendo seu histórico.

A leitura exige o SHA-256 esperado no local principal registrado; nunca recorre a uma fonte saudável para declarar saudável o disco do acervo. A conferência não escreve nas mídias. Os resultados físicos e remotos são separados, com paginação de 50 itens, erros por arquivo, pausa, retomada e recuperação da interrupção. Retomar lê novamente a seleção inteira. A opção remota usa apenas a conta correspondente e as cópias gerenciadas, conferindo tamanho, identidade, pasta, versão estável e hash do provedor ou leitura integral. Falta de conta ou de prova remota deixa o Drive pendente, mesmo que a cópia física esteja correta.

Os recibos periódicos são acompanhamento pontual de saúde, sem classificação de fontes para exclusão. Liberar espaço continua exigindo uma nova conferência própria. A restauração do catálogo invalida filas incompletas e descarta recibos locais usados pelo agendamento; o histórico dos resultados permanece. A execução conserva o modo de recursos, a prevenção de suspensão e a parada explícita já existentes. Esta etapa não acrescenta limite de banda nem vigilância instantânea de alterações no disco.

### Avisos de etapas

A barra do catálogo oferece avisos recentes/anteriores, contador de não vistos e marcação até o último aviso consultado, preservando eventos mais novos. São acompanhados análise, descoberta, planos/cópias, envio, recuperação, conferência de fonte, adoção e integridade. Os avisos identificam etapa concluída, pronta para aprovação ou com pendência; os detalhes continuam na área correspondente.

Enquanto a janela está oculta, um monitor agrupa transições após cinco segundos sem novas transições e encaminha um aviso genérico ao Windows, sem nomes de arquivos ou caminhos. A opção pode ser desativada; o histórico interno permanece. A tentativa de entrega é registrada antes do envio para impedir repetição após falha/reabertura. Uma falha da API não altera o resultado da tarefa e fica visível na área de manutenção.

Foi utilizado o [plugin oficial de notificações do Tauri](https://v2.tauri.app/plugin/notification/), com versão fixada compatível com a base Tauri existente. A documentação ressalta a necessidade do aplicativo instalado no Windows e diferenças de identificação durante desenvolvimento. A chamada aceita pela API não prova exibição ao usuário; a entrega pelo centro de notificações, suas políticas de silêncio e o aplicativo instalado precisam de homologação própria. Nenhum envio ao Google ou comunicação com outra pessoa faz parte dos avisos.

### Evidências da manutenção

A suíte Rust completa passou com **261 testes, zero falhas e oito optativos ignorados**. A suíte do novo catálogo passou com **99 testes**. Os testes novos incluem prazo/volume correto no agendador, pausa explícita, reinício, substituição de seleção antiga, ausência de fallback para uma fonte saudável, saúde física/remota separada, leitura integral do servidor local quando falta hash, hash remoto divergente, vínculo da conta na retomada, agrupamento/deduplicação dos avisos, nova notificação após tentativa repetida com falha, paginação e migração 12→13 com rollback. Após ajustar a mensagem de pausa, os seis testes de manutenção passaram novamente. A suíte frontend completa passou com **169 testes em 31 arquivos**; a primeira execução junto dos testes nativos pesados teve duas falhas de prazo em fluxos legados, e a repetição passou sem alterar seus limites. TypeScript/Vite, executável Windows, Clippy de todos os targets com `-D warnings`, formatação e `git diff --check` aprovados.

O smoke Tauri/WebView2 real foi ampliado em `scripts/smoke-version-adoption.mjs` e passou em `artifacts/version-adoption/1795390503053-1b8b995e-26c7-4eea-808f-4d70649a8cbe/result.json`. Além dos fluxos anteriores, verificou leitura local das duas cópias recuperadas, detecção de uma cópia alterada, retomada após corrigir os bytes, Drive pendente sem conta, avisos duráveis e marcação dos consultados. Com o aplicativo fechado, o teste envelheceu apenas os recibos do perfil sintético; ao reabrir, aguardou e confirmou a execução pelo monitor periódico real, sem chamar diretamente o comando de início. Uma espera pela ponte nativa foi acrescentada à automação depois de detectar uma tentativa de consulta antes da carga da terceira janela.

Foram **14 auditorias A/AA**, nos dois temas, sem violações detectadas nas telas exercitadas. A interface final passou pela verificação de largura a 780 px. Hashes das fontes sintéticas e das cópias anteriores permaneceram iguais; zero erros JavaScript e zero operações com o Google. A exibição real de notificações pelo centro do Windows não foi afirmada por esse teste. A regressão global anterior também passou no executável atualizado em `artifacts/global-catalog/desktop-1795390523113-1c0f78cc-aa4d-4ef3-91e8-f7979993236d/result.json`, mantendo revisão, comparação de fotos/vídeos, cópias, Biblioteca, organização e relatórios por fonte.

## Continuidade: curadoria por motivo e metadados entre versões

`curation_queue.rs` e `CurationQueue.tsx` acrescentam **Sugestões e aprovação em lote** à revisão, mantendo o detalhe da captura ao lado. Há filas para cópias idênticas, arquivos sem versões vinculadas, possíveis edições, RAW/conjuntos complementares, mais resolução disponível, casos que precisam de comparação e capturas de bursts. As propostas respeitam os vínculos e as separações já registrados; não ligam capturas automaticamente nem confundem burst com duplicata.

O filtro percorre blocos de até 50 capturas com cursor e informa quantas foram consultadas. Um bloco filtrado vazio pode ter continuação, apresentada explicitamente. Os dados vêm do inventário e dos metadados já armazenados; abrir a fila não relê todos os originais. A escolha parte da fonte, mas inclui todas as versões vinculadas conhecidas nas outras fontes. O progresso de uma análise pode atualizar a lista sem fechar uma conferência em andamento.

A preservação em lote atua nos conteúdos pendentes da proposta, mantendo escolhas anteriores de preservar ou não incluir. Para uma possível redução, a primeira etapa sugere preservar a versão com mais resolução e centralizá-la; a menor continua pendente, sem cópia desnecessária imposta pelo lote. Após a centralização, a substituição é uma nova proposta, com confirmação visual por captura. Edições identificadas, RAW/JPEG, proporções diferentes, metadados conflitantes e arquivos sem leitura confirmada mantêm seus bloqueios e avisos. Resolução ou tamanho não comprovam qualidade nem equivalência visual.

Antes de aprovar, o resumo enumera os arquivos e cada efeito. O backend recalcula a proposta, valida a revisão e uma assinatura dos atributos/metadados e verifica novamente o SHA-256 de cada versão principal indicada. Os handles permanecem abertos até o commit; uma mudança do local registrado também invalida a aprovação. O lote é atômico: uma falha impede todas as mudanças de decisões/capas, sem alterações parciais. Um evento com os motivos e um snapshot permitem desfazer o lote inteiro por qualquer conteúdo participante. Aprovar não copia, envia ou apaga arquivos, nem torna versões com bytes diferentes elegíveis para exclusão por hash.

`metadata_merge.rs` e `MetadataMerge.tsx` acrescentam a conciliação dentro da comparação. A pessoa escolhe qual versão receberá informações da outra no catálogo. Campos ausentes ou estimados recebem sugestões; valores confiáveis diferentes são conflitos, sem seleção automática. GPS é tratado como um par de coordenadas da mesma origem. Ajustes manuais do destino têm prioridade e não são substituídos silenciosamente.

O conjunto permitido cobre data de captura, fabricante/modelo, GPS, altitude, ISO, abertura, exposição, distância focal e nomes de localidade quando disponíveis e válidos. Resolução, software de edição, codec, duração e demais atributos próprios da versão não são transferidos. A conciliação exige versões já vinculadas à mesma captura e confere revisão e assinatura novamente na gravação. Os valores ficam em overlays do catálogo com ID, nome, SHA-256 e campos de origem congelados; os metadados embutidos, evidências brutas e mídias permanecem intactos. A busca e os sinais de data/equipamento são atualizados. Há histórico, desfazer da última conciliação e remoção dos valores reunidos; uma nova leitura reaplica as escolhas sem acumular alterações sobre a base.

Foi corrigida a monotonicidade da revisão: ajustes de metadados avançam o relógio mesmo sem criar um evento de curadoria. O próximo evento agora reserva um ID superior aos dois contadores, evitando reutilizar uma revisão antiga. Estas funcionalidades reutilizam as tabelas existentes do schema 13; os overlays, histórico, decisões e motivos já participam do backup e da exportação legível. Não acrescentam uma credencial nem uma operação com o Google.

### Verificação da curadoria

A suíte Rust completa passou com **272 testes, zero falhas e oito optativos ignorados**. Após os ajustes de aprovação e apresentação das propostas, os **102 testes do catálogo** passaram novamente, assim como Clippy de todos os targets com `-D warnings`. Os casos novos cobrem paginação filtrada vazia com continuação, seleção duplicada/fora da fonte, decisões anteriores, assinatura de evidência alterada sem avanço do relógio, substituição com primário adulterado, atomicidade/desfazer do lote, redução pendente aguardando centralização, origem e conflito de metadados, índices atualizados, prioridade de ajustes manuais, restauração de overlay anterior e rejeição durante encerramento.

A suíte frontend completa passou com **179 testes em 33 arquivos**. O teste legado de importação passou isoladamente, mas excedeu seu prazo no paralelismo padrão da suíte. Limitar o Vitest a dois workers fez a suíte inteira passar sem alterar timeouts, asserções ou o fluxo de importação; o limite foi incorporado à configuração. Depois da compactação visual, os **24 testes das cinco telas afetadas** passaram; a identificação nominal da versão substituta foi conferida novamente nos seis testes da fila. Builds TypeScript/Vite e Windows aprovados. O Vite ainda avisa sobre o chunk principal pouco acima de 500 kB; as duas novas telas são carregadas sob demanda.

O teste nativo usa somente PNGs e JSON Takeout sintéticos em perfil isolado. A primeira execução encontrou um seletor de automação ambíguo entre opção e pill; a segunda consultou a decisão antes do término do comando assíncrono. Os seletores e a espera foram corrigidos. A inspeção das capturas também revelou miniatura sem limite de tamanho, corrigida com dimensões explícitas, e excesso de explicações na lista, movidas para detalhes expansíveis. Estes ajustes não alteram as evidências ou a exigência de confirmação.

A regressão global passou no executável desta continuidade em `artifacts/global-catalog/desktop-1795393859568-5ba9e8ad-1ec0-44a5-a168-6cdf4e3413d9/result.json`: comparação sincronizada de fotos/vídeos, seis cópias físicas, Biblioteca, organização, backup/exportação e conferência por fonte, com zero erros JavaScript, fontes/configuração legada intactas e zero operações com o Google. Nenhuma ocorrência foi classificada para exclusão sem proteção remota. Este resultado antecede somente a identificação nominal da versão substituta no resumo; o cenário novo abaixo verifica essa apresentação no executável final.

`npm run test:curation` passou no executável final em `artifacts/curation-merge/1795394129106-ebe04eff-9ed9-4269-bb89-ccffdd4f1e3e/result.json`. O cenário exercitou data/GPS do Takeout reunidos no original maior, procedência com SHA da versão doadora, desfazer da conciliação, sugestão inicial preservando somente a maior, redução mantida pendente, cópia física verificada, nova proposta com nome da substituta, bloqueio até confirmação visual e aprovação/desfazer do lote. O backup/exportação legível contém as escolhas e a procedência. Hashes dos PNGs e JSON de origem permaneceram iguais; zero erros JavaScript e zero operações com o Google.

Foram oito auditorias A/AA sem violações detectadas, cobrindo as telas novas nos dois temas. Fila e resumo passaram pela verificação de largura a 780 px. As capturas finais usam também `color-scheme` coerente com o tema, incluindo os controles nativos. As evidências não homologam o acervo inteiro, equivalência visual automática ou uma conta real no Drive; essas frentes continuam com os limites descritos acima.

## Retomada em 03/12/2026: lugares e evidências visuais

Este pacote consolida o trecho de navegação geográfica e indícios visuais que estava em andamento após a última entrega documentada. A implementação permanece local, na branch `fix/fases-0-1`, sobre a versão de desenvolvimento 0.30.0-beta.1.

### Biblioteca por lugar e período

**Biblioteca → Explorar lugares e períodos** abre um mapa local com regiões e meses. Há ampliação, deslocamento por controles/setas e uma lista de regiões acessível por teclado. Escolher região ou mês inicia uma busca; a busca pode ser salva como coleção e continua disponível após reabrir. Carregamento, falha com nova tentativa, ausência de GPS e região vazia têm estados próprios. Respostas atrasadas de outra fonte são descartadas e uma revisão nova limpa a seleção antiga.

Foi corrigida a consulta SQLite que falhava ao escolher a versão principal. Mapa, apresentação da Biblioteca e filtro geográfico agora compartilham a escolha de uma versão preservada com cópia central por captura. O GPS de outra versão preservada não faz a captura aparecer em uma região diferente daquela apresentada no mapa. O contexto da fonte considera as versões centralizadas da captura: uma principal que veio de outra fonte não apaga essa associação. Metadados de versões excluídas não viram localização da captura.

O mapa usa o desenho local Natural Earth e os dados já indexados, sem serviço de mapas/geocodificação remoto. A seleção inicial mantém contexto regional; os marcadores e suas bordas conservam tamanho legível ao ampliar. A navegação não oferece mapa de ruas, inferência automática de viagens nem resolução de lugares ausentes. A lista de períodos informa o limite de 120 meses mais recentes na área. Um agrupamento no mapa não altera relações, preservação ou arquivos.

### Comparação e continuidade da revisão

O comparador apresenta a evidência aproximada das prévias: proximidade no mesmo enquadramento, possível recorte, alteração de cor/exposição, diferenças relevantes ou detalhe insuficiente. Recorte e tratamento detectados bloqueiam a proposta de substituição e encaminham as versões para a fila de possíveis edições. Os testes verificam tanto a avaliação individual quanto a aprovação em lote: um lote preparado antes de conhecer um recorte é rejeitado sem alterar decisões. Vínculos manuais entre hashes visuais distantes também deixaram de ser descritos como proximidade visual.

Os indícios usam prévias reduzidas e não comprovam equivalência, nitidez ou superioridade. A preservação e a confirmação humana continuam independentes da análise. O schema 14, já iniciado no workspace, mantém os indícios e substituições aprovadas; a retomada acrescenta teste específico da migração 13→14 e do rollback em caso de conflito.

O percurso real também revelou que clicar na fonte já selecionada esvaziava o inventário sem refazer a consulta. A seleção agora recarrega a lista, com regressão frontend e passagem repetida no aplicativo. Esse recarregamento não inicia análise dos originais.

### Conferência do pacote

`npm.cmd run test:curation` agora inclui mapa, deslocamento por teclado, mês, coleção geográfica após recarga e comparação de recorte/tratamento. O cenário usa a ponte Tauri/SQLite/WebView2 e apenas PNGs/JSONs sintéticos em perfil isolado. As cópias centrais são verificadas antes das tentativas de substituição; os originais sintéticos são conferidos por SHA-256 ao final. A rotina também foi adicionada ao CI Windows, com publicação apenas dos resultados e capturas sintéticas; o CI remoto não foi disparado nesta execução local.

Execução nativa aprovada: `artifacts/curation-merge/1796329501790-085ad534-ca79-4cd5-96b5-67becfc65519/result.json`. Ela conserva o fluxo anterior de conciliação, lote, cópia e desfazer e acrescenta os casos acima. Foram 16 auditorias A/AA nos dois temas, sem violações detectadas; mapa e resumo a 780 px sem transbordamento. Zero erros JavaScript e zero operações com o Google. Capturas permanecem no mesmo diretório. A primeira passagem corrigiu um seletor ambíguo da automação; a segunda revelou o defeito real de seleção repetida da fonte, corrigido antes da execução aprovada.

| Verificação local em 03/12 | Resultado |
| --- | --- |
| `npm.cmd test` | 187 testes aprovados, 34 arquivos |
| `cargo test --manifest-path src-tauri/Cargo.toml -- --test-threads=1` | 283 aprovados, zero falhas, 8 optativos ignorados |
| `npm.cmd run build` | TypeScript e Vite aprovados |
| `cargo build --manifest-path src-tauri/Cargo.toml` | Executável Windows de desenvolvimento compilado |
| `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` | Aprovado após ajustar a inicialização de `Snapshot`, preservando o comportamento; os 5 testes de grupos foram repetidos e passaram |
| `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check` | Aprovado |
| `npm.cmd audit --audit-level=moderate` | Zero vulnerabilidades reportadas |
| `npm.cmd run test:curation` | Ponte nativa, mapa/coleção, indícios visuais e regressão anterior aprovados |

Logs das suítes e do Clippy: `artifacts/validation-2026-12-03/`. O Vite mantém o aviso sobre o chunk principal de aproximadamente 505 kB; mapa e curadoria continuam carregados sob demanda. O build Rust informa a criação da biblioteca pelo linker Windows, sem falha de compilação. As oito exclusões da suíte padrão continuam explícitas; este pacote não comprova escala de 1 TB, equivalência visual automática, todos os formatos/equipamentos ou proteção com uma conta Google real.

Para conferir o mesmo perfil sintético da automação no aplicativo compilado, a partir da raiz do projeto:

```powershell
$taskPreviousDataDir = $env:LUMINA_DATA_DIR
try {
  $env:LUMINA_DATA_DIR = Join-Path $PWD "artifacts/curation-merge/1796329501790-085ad534-ca79-4cd5-96b5-67becfc65519/profile"
  & .\src-tauri\target\debug\lumina.exe
} finally {
  $env:LUMINA_DATA_DIR = $taskPreviousDataDir
}
```

Em **Biblioteca**, abra **Explorar lugares e períodos** ou selecione a coleção **Lugares QA**. Na fonte **Synthetic visual cases**, abra **Inventário de arquivos**, selecione `scene.png` e compare com `crop.png` ou `color.png` para conferir os motivos apresentados. São dados sintéticos com um acervo de teste próprio.

## Segundo pacote de 03/12/2026: vídeos e backup automático do catálogo

### Vídeos com evidência temporal e áudio

**Revisar capturas → Encontrar possíveis versões de vídeos** inicia a análise dos vídeos do contexto de fontes selecionado. O comparador de dois vídeos também permite iniciar a análise daquele par. Abertura da tela só consulta evidências existentes; ler as mídias requer essa ação explícita. O trabalho compartilha a fila de execução do catálogo, persiste o progresso de cada momento e permite pausa/retomada, inclusive após reiniciar o aplicativo.

São oito posições distribuídas pela duração do vídeo. Cada imagem é reduzida para extrair hash de diferenças, distribuição espacial de cores e detalhe; o áudio próximo dessas posições é reduzido a volume, envelope e espectro. O catálogo guarda características pequenas, sem copiar quadros ou áudio para o banco. A leitura usa FFprobe/FFmpeg empacotados, processos limitados e arquivos abertos somente para leitura após conferir SHA-256. A análise distingue duração diferente, diferença visual observada, possível diferença de áudio, possível recompressão e resultado inconclusivo. Vídeos pouco detalhados, silenciosos ou com múltiplas faixas não recebem uma conclusão de proximidade integral. Capas anexadas não são escolhidas como faixa de vídeo em movimento.

Perfis completos de duração próxima entram na paginação global de candidatos. A comparação das amostras filtra os candidatos antes de apresentá-los como possíveis recompressões. Relações manuais continuam visíveis e correções anteriores continuam respeitadas. A análise não vincula capturas, muda preservação, autoriza substituição nem libera arquivos das fontes. Oito momentos não provam igualdade: legendas, faixas adicionais, mudanças entre amostras, offsets, subclipes e diferenças finas exigem revisão. A reprodução sincronizada manual continua disponível.

### Agendamento, retenção e proteção dos pacotes

**Proteção e catálogo → Backup automático do catálogo** oferece intervalos de 1, 7 ou 30 dias, retenção de 3, 7, 14 ou 30 versões locais automáticas e envio opcional ao Drive. O padrão é desativado. Ao ativar, o primeiro backup fica elegível para o temporizador de manutenção; os seguintes respeitam o intervalo após conclusão. O temporizador roda a cada 30 segundos enquanto o Lumina estiver aberto, inclusive na bandeja, e aguarda outros trabalhos. Não há tarefa no Agendador do Windows nem execução com o aplicativo encerrado.

Também é possível criar agora usando a configuração salva. Essa criação solicitada fica registrada como manual e não entra na remoção automática. A configuração remota fica vinculada à conta Google conectada ao salvar; uma troca de conta não redireciona trabalhos existentes. Pausa, interrupção e erro deixam uma tentativa pendente para retomada explícita, bloqueando novos backups automáticos. Encerrar a tentativa mantém seus arquivos locais/remotos e libera uma próxima tentativa a partir de uma hora depois. Restaurar um catálogo desativa agendamento e envio remoto, remove o vínculo de conta da configuração e invalida tentativas históricas incompletas.

Cada pacote usa a API de backup do SQLite e inclui exatamente `catalog.sqlite`, `catalog.json`, `organization.ndjson`, `LEIA-ME.txt` e `manifest.json`. Criação, exportação legível e hashes consultam cancelamento. Os snapshots novos saem do modo WAL antes da publicação. A conferência abre imagens SQLite imutáveis, com caminhos URI escapados, sem criar ou consultar arquivos auxiliares não incluídos no manifesto. A exportação faz streaming das tabelas, incluindo perfis de vídeo e histórico de backup, sem credenciais ou mídias. Falhas removem somente os arquivos conhecidos do novo pacote incompleto, sem remoção recursiva.

A retenção roda após um novo backup **automático concluído e conferido**. Atua apenas sobre versões automáticas registradas neste catálogo e dentro da pasta gerenciada. Antes de remover, confere identidade, hashes, caminho canônico e lista de arquivos; links, junções, pacotes alterados e arquivos extras impedem a remoção e geram aviso. Backups manuais, exportações externas e tentativas pendentes são mantidos. A retenção não apaga pacotes remotos.

No Drive, os cinco arquivos ficam em `Catalogos/<id do pacote>`, dentro da pasta gerenciada do acervo. IDs remotos são persistidos antes de criar arquivos. O envio usa sessões retomáveis protegidas pelo Windows, consulta a posição confirmada pelo servidor e reutiliza os mesmos IDs após falha. Cada arquivo é conferido por SHA-256 do provedor ou leitura em streaming dos bytes, com identidade, tamanho e versão remota estável. Propriedades declaradas pelo próprio aplicativo não servem como prova de conteúdo. O manifesto é enviado por último, após conferir os outros quatro arquivos. Nenhum objeto remoto existente é sobrescrito para corrigir uma divergência.

A recuperação de um pacote remoto é feita baixando seus cinco arquivos para uma pasta e usando a restauração assistida já existente. Não há download direto desses pacotes pela interface nesta entrega. O backup do catálogo não contém fotos/vídeos e não é evidência de proteção das mídias.

### SQLite e regressões

O schema 15 acrescenta perfis/trabalhos de vídeo e configuração/histórico de backup. A migração é transacional, com rollback em caso de conflito, e mantém o agendamento inicialmente desativado. A coleta inicial de avisos foi movida para depois da criação de todas as tabelas, para migrar catálogos antigos corretamente. Os novos trabalhos participam dos avisos agrupados e dos controles de encerramento do aplicativo.

`rusqlite` passou de 0.32 para 0.39, embarcando SQLite 3.51.3. A versão anterior trazia SQLite 3.46.0, afetado pela falha de concorrência WAL corrigida na [versão oficial 3.51.3](https://www.sqlite.org/releaselog/3_51_3.html). Foram ajustadas conversões de tamanho para os inteiros suportados pelo driver novo, mantendo checagem de intervalo. Os snapshots seguem a orientação do SQLite de [usar imagens independentes fora do modo WAL](https://www.sqlite.org/wal.html) para cópias portáveis.

### Validação e como conferir

| Verificação local | Resultado |
| --- | --- |
| `npm.cmd test -- --reporter=dot` | 196 testes aprovados em 36 arquivos |
| `cargo test --manifest-path src-tauri/Cargo.toml -- --test-threads=1` | 299 aprovados, zero falhas, 8 optativos ignorados |
| Regressões de backup após priorizar pendências no histórico | 8 aprovadas, incluindo 1 caso novo: uma tentativa pendente continua visível após mais de dez backups manuais; total de 300 cenários Rust distintos aprovados entre a suíte e essa rodada |
| Regressões de vídeo após ajuste do Clippy | 10 aprovadas, incluindo extração real com FFmpeg e retomada de perfil parcial |
| Interface dos dois fluxos após ajuste de texto | 9 testes aprovados novamente |
| TypeScript/Vite e executável Windows | Compilados com sucesso |
| Clippy em todos os targets com `-D warnings` e `cargo fmt -- --check` | Aprovados |
| `npm.cmd audit --audit-level=moderate` | Zero vulnerabilidades reportadas |
| `npm.cmd run test:curation` | Aprovado no executável final; 22 auditorias A/AA nos dois temas sem violações detectadas, zero erros JavaScript |

Os testes novos cobrem extração de oito momentos e áudio de vídeos gerados, recompressão, alteração de volume, duração diferente, mudança visual em momento tardio, pouco detalhe, silêncio, múltiplas faixas, perfil corrompido, pausa e continuação de perfil parcial, fontes intactas e paginação de candidatos. Para backup, cobrem opt-in, espera por trabalho ativo, pausa/reabertura, retenção que preserva manuais e arquivos extras, falha de exportação sem deixar pacote incompleto, paths com espaços/Unicode/`#`/`%`, migração/rollback e restauração com automação desativada. O transporte remoto usa um servidor HTTP de teste para interromper envio, consultar a posição confirmada, retomar sem duplicar objetos, bloquear o manifesto quando faltam arquivos, verificar bytes sem hash do provedor e rejeitar corrupção ou conta diferente. Isso não substitui o teste com Google real.

Evidência nativa final: `artifacts/curation-merge/1796332933082-a82ccac5-b554-4b62-b097-827bc696e562/result.json`. O complemento `video-backups.json` registra as três classificações de vídeo, 32 momentos processados com pausa/retomada, o backup criado pelo temporizador real de manutenção e uma criação solicitada agora. Fontes, perfis, acervo e pacotes são exclusivamente sintéticos e isolados. Nenhuma operação com uma conta Google ocorreu. A rotina conserva os casos anteriores de mapa, coleção, conciliação, substituição e desfazer; a geometria do comparador e os novos fluxos também foram conferidos a 780 px. As capturas `video-evidence-detail.png` e `catalog-backup-settings-detail.png` mostram diretamente as áreas novas.

Logs e resumo: `artifacts/validation-2026-12-03-video-backups/`. O resumo registra também o SHA-256 do executável final. O Vite mantém o aviso do chunk principal de aproximadamente 515 kB; o linker Windows informa a geração da biblioteca, sem impedir o build. O CI foi atualizado para incluir os novos casos nativos e seus resultados sintéticos, mas não foi executado remotamente nesta sessão. As alterações permanecem no workspace de desenvolvimento, sem publicação de release ou instaladores.

Para abrir o mesmo perfil sintético com o executável testado:

```powershell
$taskPreviousDataDir = $env:LUMINA_DATA_DIR
try {
  $env:LUMINA_DATA_DIR = Join-Path $PWD "artifacts/curation-merge/1796332933082-a82ccac5-b554-4b62-b097-827bc696e562/profile"
  & .\src-tauri\target\debug\lumina.exe
} finally {
  $env:LUMINA_DATA_DIR = $taskPreviousDataDir
}
```

Na fonte **Synthetic temporal videos**, abra **Revisar capturas** para consultar o trabalho ou **Inventário de arquivos** para comparar `video-original.mp4` com `video-recompression.mp4`, `video-audio.mp4` e `video-edited.mp4`. Em **Proteção e catálogo**, consulte os dois trabalhos concluídos. O teste deixou o agendamento desativado após conferir o disparo real; habilitar e salvar torna uma nova tentativa elegível, e as seguintes respeitam o intervalo após conclusão.

Continuam fora do aceite: uma conta Google real, o acervo pessoal de 1 TB, endurance prolongada, todos os codecs/equipamentos e instaladores de distribuição. A análise de vídeos continua sendo indício para revisão e o pacote do catálogo continua separado das mídias.


## Pacote de 04/12/2026: organização por versão e sugestões de bursts

Na **Biblioteca**, abra uma captura e selecione uma versão preservada. **Organização desta versão** mostra as tags e os álbuns manuais herdados da captura e permite incluir só naquela versão, remover só dela ou voltar a usar a regra da captura. Uma inclusão explícita sobrevive à retirada da tag compartilhada; uma remoção explícita continua valendo se a captura voltar a receber essa tag. Favoritos permanecem na captura. Coleções por filtros são calculadas pela busca e não recebem associações manuais.

As exceções pertencem à identidade SHA-256, valendo para todas as cópias dos mesmos bytes, e acompanham a versão ao vincular ou separar capturas. A busca encontra a captura se uma mesma versão preservada e centralizada satisfizer conjuntamente tags (incluindo descendentes), álbum e demais filtros de versão; não combina a tag de uma versão com o álbum de outra. Os filtros de contexto da fonte continuam abrangendo a captura. A organização compartilhada continua disponível na seleção em lote. Alterações específicas têm histórico, revisão concorrente e desfazer pelos participantes da captura. Versões com organização efetiva diferente não recebem proposta de substituição; editar uma associação específica invalida o recibo de substituição anterior que envolva aquela versão.

No comparador de duas fotos/RAW, **Sequência de fotos** apresenta indícios de burst separadamente do vínculo como versões. A leitura EXIF prioriza `Composite:SubSecDateTimeOriginal`, preservando frações de segundo e o offset quando explícito. Datas sem offset continuam sendo horários de câmera; não são alinhadas a instantes com offset. A extração de metadados passa à versão 2, mantendo compatibilidade com as prévias já existentes. Relatórios de versões anteriores são atualizados quando a mídia está acessível e continuam disponíveis como histórico quando o disco está offline; uma falha de metadados na releitura conserva a evidência anterior. Atualizar a análise da fonte permite ler os novos marcadores; atualizar sugestões indexa as prévias e os dados disponíveis.

A sugestão requer imagens semelhantes, modelo conhecido e momentos dentro de três segundos. Seriais conhecidos incompatíveis e identificadores Apple de burst diferentes impedem a sugestão. Horários idênticos não bastam: nesse caso, são necessários marcadores Sony de captura contínua com posições de sequência distintas e próximas. Modos de bracketing/panorama, posições iguais, datas estimadas e relógios incompatíveis não satisfazem essa regra. Proximidade visual quase idêntica sem marcador específico permanece inconclusiva para reduzir confusão com recompressões. Os sinais usam índices temporais e paginação por cursor. Um modelo igual não comprova que seja o mesmo aparelho; metadados podem ter sido copiados.

**Dispensar sugestão de burst** grava a correção para o par de identidades, independentemente da ordem, preservando-a em recargas e novas análises. **Reconsiderar** ou desfazer permite rever a escolha. Isso não apaga relações manuais nem elimina candidatos próximos por outros motivos. **Conferir agrupamento deste par** abre a explicação dos efeitos e exige confirmação separada; cancelar não muda o catálogo. Confirmar mantém as duas capturas distintas, preserva ao menos uma versão de cada e escolhe a captura da esquerda como capa inicial. Exclusões prévias precisam ser revistas quando impedem formar o grupo. O agrupamento pode ser desfeito e não copia nem apaga arquivos.

O schema 16 acrescenta exceções por versão, sinais temporais e sugestões dispensadas. A migração é transacional e conserva associações compartilhadas. Snapshots históricos de desfazer continuam legíveis com os novos campos opcionais. Os pacotes SQLite e a exportação `organization.ndjson` incluem as novas tabelas; restauração recupera também as exceções e correções. Não há classificação automática definitiva de burst, seleção automática de melhor quadro ou homologação de todos os fabricantes.

### Validação do pacote de 04/12

| Verificação local | Resultado |
| --- | --- |
| `npm.cmd test` | 205 testes aprovados em 38 arquivos |
| `cargo test --manifest-path src-tauri/Cargo.toml -- --test-threads=1` | 315 aprovados, zero falhas, 8 optativos ignorados |
| Atualização de relatórios antigos | Offline mantém relatório e miniatura; online atualiza a extração sem invalidar derivados |
| TypeScript/Vite e executável Windows | Compilados com sucesso |
| Clippy em todos os targets com `-D warnings`; `cargo fmt -- --check` | Aprovados |
| `npm.cmd audit --audit-level=moderate` | Zero vulnerabilidades reportadas |
| `npm.cmd run test:curation` no executável final | Aprovado; 26 auditorias A/AA nos dois temas sem violações detectadas; zero erros JavaScript |

A suíte cobre herança/inclusão/remoção/reset, descendentes de tags, filtros combinados satisfeitos pela mesma versão preservada/centralizada, revisões antigas, no-op, álbuns automáticos rejeitados, vincular/separar, desfazer, migração 15→16 com rollback, bloqueio de substituição e invalidação de recibo, backup legível e restauração. Bursts incluem frações de segundo, seriais incompatíveis, bases de relógio distintas, posições Sony contínuas, bracketing/posição repetida com horários iguais, dispensa/reconsideração/desfazer, indexação temporal e paginação. Os dois casos de atualização de relatórios foram acrescentados após identificar que a troca de versão poderia ocultar dados de uma fonte offline; a suíte completa, o build e a regressão nativa foram repetidos após a correção.

Evidência nativa final: `artifacts/curation-merge/1796391040226-9252185b-8175-4306-a34e-9057386ad94d/result.json`, com complemento `version-organization-bursts.json`. O teste usa seis JPEGs gerados e grava EXIF apenas na preparação desses arquivos sintéticos. Confere a leitura real de frações de segundo, exceções pela interface, filtros combinados, desfazer, persistência após recarga, dispensa na ordem inversa, cancelamento sem agrupamento, confirmação de duas capturas/capa/preservação, desfazer do burst e presença das novas associações no backup. Compara SHA-256 das fontes antes/depois e mantém a regressão anterior de mapa, conciliação, recorte/cor, vídeo/áudio e backup por temporizador. São zero operações com Google e nenhum uso do acervo pessoal. Os painéis foram conferidos a 780 px sem transbordamento horizontal. Capturas diretas: `version-organization-detail.png`, `burst-confirmation-detail.png` e variantes de 780 px no mesmo diretório.

Logs e resumo com SHA-256 do executável: `artifacts/validation-2026-12-04-version-bursts/result.json`. O Vite mantém um aviso de chunk principal com cerca de 519 kB; organização por versão é carregada sob demanda. O linker Windows informa criação da biblioteca sem impedir o build. O CI foi ampliado para esses casos e seus JSONs sintéticos, sem execução remota nesta sessão. Alterações permanecem locais, sem commit, release ou instaladores.

Para conferir o perfil sintético testado, execute na raiz do projeto:

```powershell
$taskPreviousDataDir = $env:LUMINA_DATA_DIR
try {
  $env:LUMINA_DATA_DIR = Join-Path $PWD "artifacts/curation-merge/1796391040226-9252185b-8175-4306-a34e-9057386ad94d/profile"
  & .\src-tauri\target\debug\lumina.exe
} finally {
  $env:LUMINA_DATA_DIR = $taskPreviousDataDir
}
```

Na fonte **Synthetic visual cases**, abra **Biblioteca**, a captura `scene.png` e a versão `crop.png` para conferir tag removida e álbum específico. Na fonte **Synthetic fractional bursts**, abra **Inventário de arquivos** e compare `burst-1.jpg` e `burst-3.jpg`: o teste deixou essa sugestão dispensada, com opção de reconsiderar. A confirmação de burst é manual. O agendamento de backup ficou desativado depois dos testes.

Continuam pendentes uma conta Google real, validação do acervo pessoal de 1 TB/endurance, viagens/visitas geográficas, identificação DJI homologada e instaladores de distribuição. Marcadores Sony/Apple foram conferidos com metadados sintéticos, sem homologação de câmeras físicas. As sugestões continuam sendo indícios para revisão.
