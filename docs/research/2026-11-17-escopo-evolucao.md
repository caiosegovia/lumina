# Evolução do Lumina: proposta, reaproveitamento e mudança de escopo

Data: 17/11/2026, America/Sao_Paulo. Direção de Caio: explicar a evolução do próprio Lumina, identificar o reaproveitamento e esclarecer decisões; sem etapa de piloto. Este documento propõe o desenho. Não registra novas funcionalidades como implementadas e não substitui o contrato aprovado das fases 0 e 1.

Atualização em 19/11/2026: incorporadas as escolhas de redesenhar também a identidade visual, manter consulta/organização como escopo da Biblioteca e emitir notificações agrupadas do Windows. As datas das leituras técnicas anteriores continuam indicando quando foram feitas, não uma nova validação do aplicativo.

Para uma leitura integrada de jornada, modelo conceitual, reaproveitamento, frentes e validação, consultar o [plano consolidado de 19/11/2026](2026-11-19-plano-consolidado.md). O presente registro conserva o detalhamento das decisões e das referências pesquisadas.

## Resultado esperado

Caio conhece as fontes do seu acervo, inclusive as desconectadas; identifica conteúdo único, cópias confirmadas e possíveis versões; decide o que centralizar; acompanha cópia e proteção com evidência; identifica o que falta fazer em cada fonte.

A ordem de uso passa a ser: **mapear → comparar → decidir → planejar → centralizar → proteger**. Caio definiu que a liberação de espaço será inicialmente manual, orientada por um plano conferido. Não haverá remoção executada pelo Lumina neste ciclo.

O primeiro uso precisa produzir valor antes de escolher uma pasta-mestre e uma réplica. A coleção já consolidada continua sendo um estado válido do acervo.

## Jornada proposta

1. **Conhecer as fontes.** Cadastrar pastas, cartões, HDs e exportações. Analisar em sessões diferentes, manter a identidade de cada fonte e informar última observação, disponibilidade, cobertura e falhas. O cadastro também deve aceitar uma fonte conhecida ainda não analisada.
2. **Consultar o conjunto.** Visualizar o que está só nas fontes e o que já está consolidado, com filtros claros e disponibilidade da mídia. Fontes offline continuam consultáveis pelo catálogo; miniatura depende de cache existente e reprodução depende do arquivo acessível.
3. **Distinguir relações.** Separar cópia exata confirmada por hash, possível versão da mesma captura e arquivo complementar. Uma sugestão visual não tem a mesma autoridade de uma igualdade binária.
4. **Decidir versões.** Comparar e registrar preferência, manter alternativas ou deixar uma decisão pendente. Caio escolheu preservar originais e edições relevantes; reduções redundantes podem ser dispensadas após decisão. A identificação de uma redução redundante ou de uma edição relevante é uma recomendação revisável, não uma autorização automática de descarte. Cópias binariamente idênticas ocupam um único arquivo central e mantêm todas as origens registradas.
5. **Preparar centralização.** Um plano reúne várias fontes e identifica destinos, itens novos, reaproveitamento, colisões, bytes confirmados, estimativas e dependências. Caio escolheu permitir distribuir o acervo principal entre vários discos, mantendo uma única biblioteca lógica. Não exige que todas as fontes ou destinos estejam conectados ao mesmo tempo. O plano informa o que poderá ser executado agora e o que está pendente.
6. **Executar com verificação.** Reutilizar o motor existente para copiar em lotes, conferir conteúdo, evitar sobrescrita e retomar. Após interrupção ou mudança de fonte, revalidar pré-condições antes de continuar.
7. **Proteger e recuperar.** É possível começar a mapear/centralizar antes de configurar proteção. Caio esclareceu que deseja uma cópia física e outra na nuvem: o destino de proteção pretendido é remoto, não obrigatoriamente outro disco físico. Para indicar prontidão para exclusão manual, será necessária a cópia central verificada e evidência verificável da réplica remota, além das condições aplicáveis ao item. Caio escolheu envio e acompanhamento pelo Lumina, inicialmente no Google Fotos, e autorizou o Google Drive como alternativa se o Fotos não atender. A proposta adota o Drive para preservação verificável dos originais, pelas limitações da API do Fotos descritas adiante. Acrescentar recuperação guiada de mídias e catálogo.

## O que aproveitaremos

| Base atual | Como entra na evolução | Adaptação necessária |
| --- | --- | --- |
| Tauri, Rust, React, TypeScript e SQLite | Continuam como plataforma. | Refatoração incremental dos contextos e contratos. |
| SHA-256, temporários, promoção e colisões | Motor da centralização e da réplica. | Receber itens de um plano transversal, mantendo os invariantes. |
| Trabalho durável, pausa, cancelamento, retomada e eventos | Executar inventário, confirmação, cópia e proteção. | Desacoplar inventário dos destinos e explicitar capacidades por operação. |
| `sources`, identidade de volume e `source_inventory` | Ponto de partida do inventário global. | Cobertura por execução, identidade estável e conteúdo ainda não consolidado. |
| `assets`, ocorrências e proveniência já existentes | Preservar a biblioteca e o histórico atual. | Evoluir sem inventar `master_path` para arquivos que só existem na fonte. |
| ExifTool, FFmpeg, FFprobe e suporte por formato | Metadados, identificação e previews. | Permitir leitura autorizada de mídia na fonte e registrar disponibilidade. |
| Galeria, busca, filtros, visualizador e comparação | Interface de consulta e decisão. | Atender itens não consolidados e relações de versões; limitar dados retidos. |
| Tags, álbuns, favoritos, datas e desfazer | Organização virtual e decisões do usuário. | Preservar associações e preferências durante as migrações. |
| Atividade, proteção e diagnóstico | Acompanhamento das operações e das pendências. | Explicar resultado por etapa e incluir inventário/plano/recuperação. |
| Infraestrutura de temas, diálogos e correções das fases 0–1 | Reaproveitar comportamentos, acessibilidade e componentes úteis. | Redesenhar identidade, tipografia e apresentação conforme a escolha posterior de Caio, mantendo requisitos de foco, teclado, contraste e estados. |
| Testes e automação atuais | Regressão do que funciona. | Acrescentar cobertura para os novos contratos, migrações e escala. |

Reutilizar um módulo não significa mantê-lo sem alterações. Por exemplo, a cópia verificada continua útil, mas a entrada deixa de ser apenas um lote de uma fonte e passa a poder vir de um plano com várias fontes.

## O que muda estruturalmente

### Catálogo independente dos discos de mídia

Hoje o caminho operacional está fortemente ligado a `<mestre>/.lumina/catalog.sqlite`, e a configuração contém mestre e réplica obrigatórios. A proposta é um catálogo operacional local, disponível ao abrir o Lumina, com snapshots consistentes nos destinos de preservação quando configurados.

Essa mudança exige autoridade única do catálogo. Não haverá um banco local e outro no mestre editados independentemente. Caio confirmou que poderá começar com catálogo novo: neste ciclo, não será necessário desenvolver conversão de um catálogo pessoal anterior. O novo schema continuará versionado para atualizações futuras. Catálogos antigos não serão apagados ou alterados automaticamente. Não é necessário mover fotos e vídeos apenas para criar o novo catálogo.

### Conteúdo separado da localização

O modelo deve representar um arquivo observado antes de ele possuir hash confirmado ou cópia central. Depois da confirmação, várias localizações podem apontar para o mesmo conteúdo. Relações de versões conectam conteúdos diferentes; preferência e evidência de proteção ficam separadas.

É uma mudança relevante no modelo e nos comandos, não apenas uma nova tela de Fontes. As tabelas existentes são ponto de partida, e as migrações devem ser aditivas quando isso preservar os contratos com segurança.

### Acervo principal distribuído entre discos

Decisão posterior de Caio: permitir múltiplos discos para o acervo principal quando o conjunto não couber no primeiro destino de 1 TB. Isso amplia o desenho que inicialmente considerava um único mestre. O catálogo local continua único e relaciona cada conteúdo às suas localizações centrais e réplicas; a interface oferece uma biblioteca unificada.

O planejamento precisa calcular capacidade/reserva por destino e persistir a alocação de cada item. Caio escolheu receber uma sugestão por período/espaço disponível e aprová-la, podendo ajustá-la. Cada destino gerenciado tem identidade, raiz e disponibilidade próprias. O acervo distribuído não é uma réplica: espalhar arquivos únicos entre dois discos não produz duas cópias de cada conteúdo. A proteção pretendida será uma cópia remota dos conteúdos preservados no Google Drive, alternativa autorizada por Caio; capacidade, retenção e mecanismo de verificação precisam ser especificados.

O motor de cópia por arquivo continua aproveitável, mas comandos e módulos que hoje derivam todos os caminhos de um único `master_path` precisam de adaptação. Não prometer suporte a múltiplos destinos como mera alteração do formulário.

### Entrada por Meu acervo

A tela inicial passa a apresentar fontes, cobertura, conteúdos que só têm uma localização conhecida, decisões e próxima ação. Biblioteca, álbuns e descoberta continuam acessíveis como consulta. Ferramentas de cache, diagnóstico e migração física ficam em manutenção. A ordem e o agrupamento da navegação mudam conforme essas jornadas forem entregues.

## Quanto o escopo muda

| Comparação | Avaliação |
| --- | --- |
| Visão original do produto | Mantém o problema e os princípios de preservação, privacidade e evidência. |
| Fases 0 e 1 já implementadas localmente | Mantém as correções como base; o novo trabalho vai além do escopo de corrigir o fluxo existente. |
| Aplicativo atual | Mudança grande na jornada inicial e no modelo de inventário; reaproveitamento importante da infraestrutura e da biblioteca. |
| Identidade visual | Redesenho também confirmado por Caio: além da reorganização das jornadas, definir nova direção visual e aplicá-la com consistência. Reaproveitar infraestrutura e comportamentos úteis; não há troca de plataforma confirmada. |
| Acervo em vários discos | Ampliação confirmada por Caio: destinos centrais múltiplos, alocação por item, espaço por disco e réplica independente por conteúdo. |
| Cópia física + nuvem | Ampliação confirmada de objetivo: proteção remota real, evidência de envio/conferência e recuperação pelo Lumina. O fluxo atual só verifica réplica local. Drive adotado na proposta como alternativa autorizada ao Fotos; autenticação, transporte, capacidade e retenção ainda precisam de especificação. |
| Plano futuro já documentado | Inventário global, versões, Takeout, consolidação e recuperação já aparecem como direção futura. Passam a ser o objetivo principal do próximo ciclo, em entregas funcionais. |
| Remoção executada pelo aplicativo | Fora deste ciclo por decisão de Caio: o resultado será um plano para exclusão manual. |

Não há fundamento para atribuir uma porcentagem de reescrita ou prazo preciso antes de fechar as decisões abertas e decompor as migrações. A magnitude é qualitativa: **mesma plataforma e finalidade; evolução estrutural do catálogo e da jornada; novos casos de uso de inventário, versões e planejamento**.

## Sequência de implementação proposta

1. **Base consolidada e inventário independente.** Preservar as correções locais, definir o catálogo novo e seu schema versionado, remover dependência obrigatória dos destinos para analisar e implementar fontes com cobertura/retomada.
2. **Visão global e conteúdo exato.** Consultar arquivos das fontes, confirmar conteúdo entre fontes e separar ocorrências de arquivos únicos. Desconexão e leitura parcial precisam produzir estados verdadeiros.
3. **Relações de versões e Takeout.** Acrescentar grupos revisáveis, preferências e tratamento dos arquivos complementares. Importador Takeout usa uma origem com regras próprias de associação e conflitos.
4. **Plano transversal e execução.** Calcular destino/espaço, revisar itens e executar com o motor existente. A centralização previamente existente segue utilizável durante a evolução, conforme a compatibilidade das migrações.
5. **Proteção remota, recuperação e conclusão por fonte.** Definir e implementar o fluxo para a nuvem escolhida, incluindo envio/acompanhamento, conferência e recuperação. Acrescentar checklist da fonte, terminando em relatório para exclusão manual. A evidência deve distinguir centralização física de proteção remota confirmada; o relatório não apresenta essas duas condições como equivalentes.

Essas são entregas do produto real. Testes automatizados, verificação de migração e homologação continuam fazendo parte da implementação; não há uma etapa separada de piloto para decidir se o projeto será desenvolvido.

## Uso das referências externas

A pesquisa orienta modelos e regras, sem decisão de trocar a plataforma ou incorporar vários aplicativos. A localização e a evidência se inspiram em catálogos offline e git-annex; o agrupamento de versões no PhotoStructure; a separação das comparações no Czkawka; os casos Takeout no immich-go; a recuperação nos modelos de backup estudados.

Uma possível dependência do núcleo Rust do Czkawka precisa ser avaliada durante a implementação por compatibilidade, consumo de recursos e interface de resultados. Não foi prometida uma integração pronta. Para o Takeout, a primeira entrada proposta é pasta extraída; conexão direta com Google e ingestão de ZIP são escopos distintos.

## Decisões confirmadas nesta conversa

- **Versões:** preservar originais e edições relevantes; reduções redundantes ficam sujeitas à decisão do usuário. Caio esclareceu que dispensaria cópias repetidas e a mesma imagem com qualidade menor, preservando versões com metadados de edição, como Photoshop/Lightroom. Distinguir igualdade binária, redundância visual e evidência de edição; ausência da identificação do programa não autoriza dispensar. Essa escolha substitui a recomendação inicial de centralizar todas as versões diferentes.
- **Melhor versão encontrada posteriormente:** no cenário de uma redução já centralizada e posterior descoberta do original, Caio espera substituir pela foto com melhores atributos na comparação. Confirmou receber proposta explicada e aprová-la, inclusive em lote. Registrar evolução da versão preservada/preferida após aprovação, com histórico; não promover automaticamente uma candidata apenas por ter mais pixels nem apagar/sobrescrever conteúdos diferentes como efeito implícito.
- **Burst:** classificar sequências de capturas como burst, preservar todas as capturas e permitir escolher uma capa, conforme resposta de Caio. A capa representa o grupo na interface; não autoriza dispensar integrantes. O agrupamento é distinto de cópias/versões de cada captura.
- **RAW + JPEG:** preservar os dois formatos da mesma captura, ligados como conjunto. A presença do RAW não transforma o JPEG da câmera em redução dispensável. Cada conteúdo mantém suas ocorrências e proteção próprias.
- **Fotos com movimento:** Caio respondeu que não usa ou não sabe se possui esse tipo de mídia. Não registrar ausência comprovada nem demanda confirmada por reprodução de Live Photos/Motion Photos. A proposta mantém identificação/exceção de possíveis componentes associados para evitar descarte indevido; suporte de apresentação precisa de contrato se a presença for confirmada.
- **Comparação de vídeo:** cópias e recompressões do vídeo completo bastam neste ciclo, conforme resposta de Caio. Busca de trechos/cortes contidos em um vídeo maior fica fora do comparador deste ciclo; esses arquivos continuam preserváveis e podem ser revisados como conteúdos próprios.
- **Visualizador de comparação de vídeos:** duas versões lado a lado, com reprodução e avanço sincronizados, conforme escolha de Caio. Especificar compatibilidade de reprodução, sincronização e limites sem apresentar quadros amostrados ou uma reprodução limitada como prova de equivalência integral.
- **Edição sem identificação do editor:** apresentar alterações visíveis como possíveis edições pendentes da avaliação de Caio. Não dispensar por ausência de metadados de software.
- **Arquivos de trabalho:** Caio informou que tem apenas originais e fotos/vídeos exportados. Gestão de projetos Photoshop/Lightroom e suas dependências fica fora deste ciclo; leitura de metadados nas mídias e tratamento de JSON Takeout continuam no desenho. Arquivos inesperados devem aparecer como exceções do inventário, não como itens implicitamente dispensados.
- **Duplicatas exatas:** um arquivo por conteúdo no acervo, preservando a proveniência das ocorrências. Remoção das cópias nas fontes continua manual.
- **Limpeza:** plano conferido para exclusão manual, inicialmente. Caio escolheu consultar o roteiro no Lumina, com lista por fonte, acesso à pasta e relatório exportável. O aplicativo não executa a remoção neste ciclo.
- **Destino:** Caio disponibilizará um disco externo separado de 1 TB para o acervo principal. Isso não confirma que esteja vazio, o espaço livre atual nem que o conjunto selecionado caberá. A quantidade final de bytes deve ser calculada pelo inventário/plano.
- **Acervo distribuído:** se o conteúdo escolhido não couber no primeiro disco, Caio prefere permitir distribuir o acervo principal entre vários discos. O Lumina sugere a distribuição por período e espaço disponível; Caio aprova e pode ajustar.
- **Datas incertas:** quando faltar uma data de captura confiável, usar a data de modificação observada no arquivo, explicitamente marcada como estimativa. Preservar a proveniência e o valor original observado; copiar não deve transformar a data da cópia em nova data estimada de captura.
- **Correções de relógio:** Caio não se lembra de conjuntos com deslocamento de horário e confirmou que correções pontuais atendem por enquanto. Não acrescentar uma ferramenta específica de deslocamento temporal em lote como requisito deste ciclo. Manter correções manuais no catálogo, com proveniência/histórico e originais intactos; essa escolha não elimina as ações de data já existentes na base nem autoriza ignorar conflitos reais.
- **Correções no Google Fotos:** Caio não se lembra de ter corrigido manualmente datas/horários. Isso não prova inexistência de correções e não autoriza ignorar diferenças relevantes entre metadados embutidos e Takeout. Preservar valores/proveniência e especificar resolução de conflitos sem exigir que ele defina a hierarquia técnica de todos os campos.
- **Metadados complementares:** Caio quer reunir no catálogo informações compatíveis de versões da mesma captura e decidir conflitos. Preservar os originais e a proveniência de cada valor. Distinguir informações da captura de atributos próprios da versão, como dimensões, codec e histórico de edição; a consolidação não autoriza transferir qualquer campo entre arquivos indiscriminadamente.
- **Mídia com indícios de corrupção:** quando os bytes puderem ser copiados, sugerir preservação com alerta e procurar outra cópia saudável, conforme escolha de Caio. A inclusão passa pelo plano e preserva a condição de exceção. Verificar cópia dos bytes não prova saúde da mídia; falha de miniatura ou ausência de suporte também não provam corrupção. Arquivos ilegíveis continuam com falha/pendência explícita.
- **Proteção pretendida:** Caio esclareceu que deseja uma cópia física e outra na nuvem. Essa resposta substitui a escolha anterior de exigir outra cópia em disco físico. A interpretação corrente é acervo físico principal + réplica remota, sem um terceiro exemplar físico obrigatório.
- **Serviço e envio:** Caio escolheu Google Fotos com envio, acompanhamento e conferência pelo Lumina; depois autorizou Google Drive caso Fotos não atenda. A avaliação técnica propõe Drive para a réplica dos originais. Isso não autoriza conectar contas ou enviar dados nesta etapa de definição, nem inclui desenvolver os dois conectores.
- **Momento do envio:** concluir a cópia física primeiro; Caio iniciará o envio ao Drive em etapa separada. Aprovar/executar a centralização não inicia automaticamente upload. O painel precisa explicitar a fila de conteúdos centralizados que aguardam envio e os que aguardam conferência.
- **Conta Google:** Caio confirmou uma única conta para a capacidade informada. O primeiro conector não precisa distribuir réplicas entre várias contas. A cota efetiva ainda será consultada quando a conta for conectada.
- **Capacidade remota informada:** Caio declarou “400 GB, usando 185” e esclareceu que os 185 GB e os arquivos repetidos estão no Google Fotos. Interpretando 400 GB como capacidade total da mesma cota, a disponibilidade estimada é 215 GB, ainda sem consulta à conta e sem confirmar outros usos. Não assumir que a deduplicação libere uma quantidade conhecida. O planejamento usará a cota real e uma reserva; economia prevista não é espaço já disponível.
- **Eventual insuficiência de nuvem:** Caio quer decidir somente após conhecer o volume real. Não assumir compromisso de ampliar o plano nem autorização para selecionar definitivamente um subconjunto a proteger. O planejamento deve mostrar conteúdo escolhido, bytes a enviar, espaço efetivo e déficit, mantendo proteção/limpeza pendentes nos itens sem réplica conferida.
- **Limite inicial do conector Drive:** Caio escolheu apenas enviar e conferir a nova cópia do acervo. Inventariar/comparar conteúdo preexistente de toda a conta Drive fica fora deste ciclo. Reconciliação dos próprios envios e conferência posterior dos objetos gerenciados continuam necessárias.
- **Entrada do Google Fotos:** Caio confirmou que pode fazer a exportação pelo Takeout. O conteúdo exportado será analisado como fonte local pelo adaptador previsto, distinguindo exportação observada e estado atual do serviço. Não será necessário um conector de leitura contínua do Fotos para essa entrada. Caio esclareceu que sua preocupação mais ampla é a UX de tomada de decisão, detalhada na proposta específica.
- **Papel futuro do Google Fotos:** Caio quer manter aberta a decisão entre uso paralelo e migração/abandono. Não presumir exclusão da biblioteca remota, economia automática de cota ou retirada do serviço. A entrada Takeout e a nova proteção no Drive podem ser especificadas sem fechar essa escolha agora.
- **Álbuns do Takeout:** importar arquivos e datas; Caio reorganizará os álbuns depois. Não recriar automaticamente os álbuns do Google Fotos neste ciclo. Associação mídia/JSON, proveniência e deduplicação entre pastas da exportação continuam necessárias; álbuns próprios do Lumina seguem disponíveis para organização posterior.
- **Formato da réplica:** pastas comuns no Drive, com originais acessíveis e baixáveis sem o Lumina. Essa escolha substitui a alternativa de um repositório cifrado que dependa de ferramenta específica para recuperar os arquivos. A disposição remota deve ser compreensível e manter um único arquivo por conteúdo preservado; álbuns virtuais não exigem cópias adicionais.
- **Papel do Drive:** proteção e recuperação. Para consultar as mídias no Lumina, Caio conectará o disco do acervo; reprodução ou navegação dos originais por streaming do Drive não fazem parte deste ciclo. O catálogo pode continuar mostrando disponibilidade e estados conhecidos sem o disco conectado.
- **Recuperação:** Caio quer restaurar tanto arquivos ou períodos selecionados quanto o acervo completo. O desenho de recuperação deve distinguir recuperação das mídias e restauração do catálogo, apresentar o destino e o espaço necessário e verificar o resultado. Esses detalhes operacionais são proposta de especificação, não funcionalidades já implementadas.
- **Conflitos na recuperação — decisão confirmada:** se o destino já contiver arquivo de mesmo nome com conteúdo diferente, preservar os dois, recuperando com nome alternativo e registrando o conflito no resumo. Conteúdo idêntico pode ser conferido e reutilizado; o nome por si só não comprova igualdade. Especificar colisões adicionais e registrar o caminho final efetivo para que a retomada reconheça o resultado sem sobrescrever nem criar cópias desnecessárias.
- **Histórico do catálogo — decisão confirmada:** permitir escolher entre os backups anteriores disponíveis, além do mais recente, para recuperar tags, álbuns, organização e decisões daquele momento. A retenção será limitada, com política ainda a especificar. Proposta de operação: apresentar data e versão de cada backup, validar integridade e compatibilidade e preservar um snapshot consistente do catálogo atual antes da substituição. Após restaurar, reconciliar o estado presente dos arquivos e das cópias remotas; evidências antigas continuam históricas e trabalhos restaurados não retomam escritas automaticamente. Voltar o catálogo não apaga nem recria mídias por si só.
- **Exportação independente:** Caio quer uma exportação legível de origens, grupos, metadados reunidos e decisões, além do backup restaurável do catálogo. Especificar uma visão consultável sem o Lumina e uma representação estruturada/versionada. Backup SQLite, exportação legível e roteiro de exclusão têm finalidades diferentes; nenhum deve ser apresentado como substituto automático dos demais.
- **Prontidão para exclusão manual:** manter o requisito de proteção comprovada, agora com réplica remota verificável. Sem essa evidência, o relatório pode apresentar redundâncias e pendências, mas não classificar o item como pronto para exclusão. A verificação exata depende do serviço escolhido e não será deduzida da existência de uma pasta sincronizada local.
- **Processo:** desenvolver a evolução do Lumina; sem etapa de piloto para decidir sobre a continuidade do projeto.
- **Catálogo inicial:** Caio ainda não criou um acervo pessoal no Lumina e aceita começar com catálogo novo. Não há exigência de transportar tags, álbuns e decisões pessoais de uma versão anterior para esse início.
- **Uso contínuo:** importar novas mídias quando conectar um cartão, HD ou pasta. Ingestão automática de novas mídias do celular/nuvem não será objetivo deste ciclo. Isso é distinto do envio do acervo para proteção na nuvem, solicitado posteriormente.
- **Forma das fontes:** Caio informou que suas mídias estão em pastas comuns e cartões. A entrada Takeout continua prevista por pasta extraída; não acrescentar exploração interna de ZIP/RAR nem leitura de backups proprietários de celular como requisito deste ciclo. Se esses itens aparecerem na busca, registrar a limitação e a cobertura real, sem considerá-los examinados ou dispensados.
- **Organização do acervo gerenciado:** Caio pretende organizar pelo Lumina e manter os arquivos estáveis, sem uma rotina de mover/renomear/editar por programas externos. O desenho não precisa oferecer reconciliação interativa de edição externa como jornada principal; ainda deve detectar alterações inesperadas, ausência ou divergência de conteúdo e pedir tratamento quando necessário. Um caminho existente não equivale a integridade confirmada.
- **Janela e bandeja:** fechar pelo X mantém o Lumina trabalhando na bandeja do Windows, com opção explícita de sair, conforme resposta de Caio. Sair encerra de forma controlada e exige retomada/reconciliação posterior. Esse fluxo nativo é trabalho adicional; persistência de jobs não significa que bandeja já esteja implementada.
- **Notificações:** avisos do próprio Windows quando uma etapa terminar ou precisar de intervenção, agrupados, conforme escolha de Caio. Proposta: integrar aos eventos persistidos, evitar avisos por arquivo e repetições, abrir o contexto da etapa ao consultar o aviso e manter o resultado acessível no acompanhamento do aplicativo. Uma notificação não aprova cópia, upload, recuperação ou limpeza.
- **Suspensão automática:** evitar a suspensão automática do computador enquanto houver análises, cópias, uploads ou conferências em execução, permitindo que a tela apague. Proposta: usar solicitação temporária de energia vinculada ao trabalho ativo e liberá-la quando não houver execução, inclusive pausa/saída. Não alterar permanentemente o plano de energia nem tentar impedir suspensão/desligamento solicitados pela pessoa. Uma fila apenas aguardando disco/rede não deve manter a máquina acordada indefinidamente.
- **Modos de processamento:** Caio quer alternar entre discreto e intenso. Definir perfis de consumo/prioridade e ajustar o orçamento compartilhado de recursos, sem mudar as exigências de integridade, preservação e aprovação. Isso é uma preferência de operação, não autorização para pular verificações no modo rápido.
- **Conferências periódicas:** Caio quer acompanhar a integridade após a organização por conferências periódicas enquanto o Lumina estiver aberto, com acompanhamento e pausa. Compatibilizar com a execução na bandeja, disponibilidade das mídias, rede e modos de recursos. Frequência, cobertura e método serão especificados pela engenharia; distinguir indisponibilidade, evidência desatualizada e divergência comprovada. Essa rotina de conferência não inicia uploads de conteúdos novos nem autoriza reparos, exclusões ou restaurações automáticas.
- **Pendências:** Caio prefere aprovar a cópia dos itens resolvidos e manter grupos duvidosos pendentes; resolver um grupo não será pré-condição para centralizar os demais.
- **Revisão:** sugestões explicadas com aprovação em lote, permitindo ajustar cada grupo. A aprovação trata do que centralizar; exclusão nas fontes permanece manual.
- **Não incluir um conteúdo:** lembrar a decisão explícita ao encontrar cópias idênticas em outras fontes, permitindo reconsiderar depois. Distinguir essa decisão global por conteúdo de retirar temporariamente um item do lote. Registrar novas ocorrências e proveniência mesmo quando a inclusão continuar dispensada. A extensão da decisão depende de igualdade binária confirmada; não se aplica automaticamente a nomes iguais, versões diferentes, capturas de burst ou itens apenas semelhantes. Não incluir não equivale a apagar nem a ter backup; a ausência de proteção continua explícita no relatório. Se já houver cópias centralizadas, a decisão não remove arquivos nem seus registros de existência.
- **Revisão durante a análise:** Caio quer começar pelos resultados disponíveis enquanto uma fonte ainda está sendo analisada, com cobertura e pendências visíveis. Não alterar escolhas silenciosamente quando surgirem novas evidências. Proposta: manter o contexto da revisão estável e invalidar/revisar somente decisões e operações dependentes das evidências alteradas; aprovação anterior não abrange automaticamente novos membros do grupo.
- **Prioridade das sugestões:** Caio prefere priorizar relações bem sustentadas e manter sugestões incertas em uma fila separada. Essa separação organiza o esforço de revisão; não resolve nem dispensa automaticamente os casos incertos e não transforma suspeita em fundamento para descarte.
- **Computadores:** uso em um único computador Windows. O desenho deste ciclo não inclui edição concorrente de catálogo entre máquinas.
- **Lacuna esclarecida por Caio:** especificar o modo de trabalho completo, incluindo incrementalidade, índices do banco e reaproveitamento das ferramentas atuais de comparação e metadados.
- **Preocupação central de UX:** Caio explicitou que sua preocupação vai além de Takeout/nuvem: a tomada de decisão para duplicados, triplicados e versões precisa ter boa usabilidade. A [proposta específica de revisão](2026-11-17-ux-decisoes.md) detalha unidade de trabalho, sugestões, aprovação em lote, correção de agrupamentos e separação entre decidir, executar e liberar espaço. É proposta para avaliação, não desenho aprovado ou implementado.
- **Layout de revisão confirmado:** lista de grupos visível e detalhe do grupo selecionado ao lado. Essa escolha orienta a tela; não equivale a aprovar todos os comportamentos e recomendações da proposta de UX.
- **Identidade visual:** Caio quer redesenhar também a aparência, além de reorganizar navegação e fluxos. Isso substitui a premissa anterior de manter a identidade visual inteira. Confirmou direção sóbria e contemporânea, cores discretas e destaque para as mídias, com tema seguindo o Windows e possibilidade de escolher outro. Citou Lightroom e produtos Adobe como referências de boa experiência e informou já saber utilizar Lightroom; a edição/versão específica não foi informada. Usar essa familiaridade na proposta de organização/navegação sem inferir um pedido de editor fotográfico ou equivalência funcional com a Adobe. Os desenhos concretos ainda precisam de avaliação; as respostas definem direção, não aprovação dos exemplos. Preservar comportamentos e requisitos úteis da base atual sem exigir a conservação dos estilos antigos.
- **Biblioteca por padrão:** Caio escolheu mostrar o acervo já centralizado, com acesso separado ao inventário completo por Fontes/revisão. Centralização e proteção continuam estados separados: conteúdo centralizado ainda sem réplica remota aparece na Biblioteca com sua pendência. A comparação global permanece no catálogo, independentemente desse filtro de apresentação.
- **Limite de uso da Biblioteca:** neste ciclo, consulta e organização são suficientes; Caio não solicitou a função de copiar seleções de mídias para outras pastas/programas ou compartilhamento. Essa exclusão de escopo não altera a centralização, a recuperação seletiva/completa, o roteiro de limpeza nem a exportação legível da organização já confirmados.
- **Representação das versões na Biblioteca:** uma entrada por captura, mostrando a versão preferida e oferecendo acesso às demais versões preservadas. Não exibir cada ocorrência ou versão como outra captura por padrão. RAW/JPEG e edições permanecem distinguíveis e acessíveis; essa apresentação não muda os conteúdos preservados nem suas evidências de proteção.
- **Capa entre original e edição:** sugerir a edição preservada como capa, permitindo troca manual, conforme escolha de Caio. A preferência de apresentação é distinta da seleção de versões para preservação e da substituição aprovada de uma redução pelo original superior. Proposta: guardar a escolha humana de capa explicitamente e respeitá-la nas atualizações; se houver múltiplas edições sem preferência conhecida, explicar a sugestão e permitir escolher. Não assumir que a data de modificação identifica a edição final.
- **Reencontrar mídias e geolocalização:** Caio quer aproveitar as formas de consulta discutidas — período, viagem/evento, equipamento, nome de arquivo e fonte — incluindo a geolocalização previamente desenvolvida, com melhorias e organização. Reutilizar a base de busca/filtros, tags/álbuns, lugares e metadados; não tratar localização como módulo inteiramente novo. Isso não confirma busca semântica, reconhecimento automático de eventos ou um mapa interativo. Detalhar a integração dessas entradas na Biblioteca, sem confundir lugar da captura com localização física do arquivo.
- **Tags e álbuns entre versões:** aplicar por padrão à captura e às suas versões preservadas, permitindo exceções por versão. Essa regra não estende automaticamente a organização a todas as capturas de um burst. O modelo precisa distinguir associações compartilhadas e exceções explícitas, preservando essa organização quando mudar a versão preferida.
- **Álbuns e coleções por filtros:** Caio quer álbuns manuais e coleções cujo conteúdo se atualiza pelos filtros cadastrados, como Astrofoto de 2025. Reaproveitar consultas salvas/álbuns inteligentes existentes, adaptando filtros, hierarquia de tags e resultados por captura. A inclusão dinâmica organiza a consulta; não move arquivos nem amplia automaticamente lotes de cópia/envio ou decisões já aprovados. A aprovação mantém seu conjunto e suas evidências explícitos.
- **Tags — decisões confirmadas:** criação manual e aplicação em lote, com categorias e busca incluindo tags subordinadas. Caio quer usar temas como pássaros, animais, paisagem, astrofoto e lua, além de drone e câmera. Buscar uma categoria como Animais deve incluir capturas marcadas apenas como Pássaros quando essa relação estiver cadastrada. Reaproveitar aplicação em lote, consulta e desfazer existentes; detalhar gestão da hierarquia e sua função na busca, além da aplicação por captura já confirmada. Combinar temas pessoais com filtros técnicos sem exigir que um equipamento seja identificado apenas por uma tag. Reconhecimento visual de assuntos para sugerir tags fica fora deste ciclo, conforme a alternativa escolhida.
- **Equipamentos e vídeos — cuidado solicitado:** os drones são DJI e o problema relatado é a exibição de códigos em vez de nomes comerciais; Caio citou Mini 2 como exemplo e outro DJI sem nomear o modelo. Proposta: preservar os códigos/valores observados e sua origem, mantendo um nome canônico de exibição/consulta separado, com aliases e regras versionadas baseadas em correspondências verificadas. Não inferir modelos desconhecidos nem alterar os arquivos originais. A coleta posterior autorizada precisa identificar os códigos efetivamente presentes; não prometer uma correspondência universal código–modelo. O tratamento mais amplo de metadados de vídeos continua solicitado, mas esta resposta não confirmou erros específicos de data, GPS, duração ou orientação.
- **Avaliações — decisão confirmada:** manter favoritos e retirar as estrelas do fluxo principal. Rever os controles, atalhos e filtros dessa área para refletir a escolha; isso não exige apagar os campos ou valores históricos do banco. Favoritos são preferência pessoal e não substituem versão preferida, confiança técnica ou decisão de preservação.
- **Após confirmar um grupo:** Caio prefere manter o grupo aberto para conferir e escolher o próximo, com a lista visível. Não avançar automaticamente.
- **Entrada da revisão:** Caio prefere começar pelo cartão, HD ou pasta que deseja organizar ou liberar. O recorte é por fonte, mas a comparação permanece global, usando todas as fontes já analisadas. Conteúdos/decisões não são duplicados em catálogos independentes por fonte.
- **Fontes informadas:** 2 HDs, 4 ou 5 cartões de memória e 3 discos internos do PC, aproximadamente 9 a 10 dispositivos de origem. Isso não determina a quantidade de pastas, volumes lógicos, mídias ou bytes e não identifica automaticamente o disco de destino de 1 TB.
- **Localização inicial nos discos internos:** as mídias estão espalhadas; Caio precisa de uma busca no disco para escolher o que analisar. Acrescentar à jornada a localização de pastas com possíveis mídias, com escopo e cobertura explícitos, antes da escolha das raízes de análise. Encontrar arquivos não significa já tê-los comparado, aprovado ou copiado. Esta definição não executa buscas nos discos pessoais.
- **Mídias do WhatsApp:** Caio confirmou pastas separadas no disco e no Drive, dentro da mesma biblioteca, abrangendo tudo que vier das pastas do WhatsApp. Pretende manter apenas o que é seu e limpar o restante; isso não solicita identificação automática de autoria nem remoção pelo aplicativo. A comparação permanece global e a regra de um arquivo por conteúdo idêntico continua válida. Especificar o destino único quando houver procedências múltiplas, mantendo todas registradas. Caio ressaltou que essa organização é apenas uma fração do escopo; não transformar WhatsApp em uma frente central ou outro catálogo.
- **Ordem inicial:** avançar fonte por fonte, mostrando claramente o que ainda não foi analisado. Não exigir um inventário inicial de todos os dispositivos para começar decisões e centralização; novas evidências podem gerar as propostas de revisão já previstas.
- **Reutilização de cartões:** Caio esvazia/formata e reutiliza os mesmos cartões. Proposta: manter histórico das entradas/análises e distinguir o conteúdo atual das ocorrências históricas. A conclusão anterior não libera o novo conteúdo. Identidade ambígua após formatação deve ser reconciliada explicitamente; nome, letra de unidade e nomes de arquivos reutilizados não bastam para herdar identidade ou evidências antigas.
- **Resumo de conclusão por fonte:** Caio quer visualizar cobertura e pendências, além da lista por arquivo. O resultado se limita ao escopo efetivamente analisado; uma pasta não representa todo o disco. Explicitar falhas, itens fora do suporte/escopo e condições de preservação/proteção antes de indicar o que pode ser removido manualmente.
- **Caso de uso destacado:** Caio não lembrou de um exemplo específico, mas destacou fotos muito copiadas, muitas versões e, principalmente, a quantidade de fontes das mídias. O desenho deve facilitar localizar todas as ocorrências conhecidas e reutilizar decisões globais entre fontes. A estimativa de dispositivos foi informada posteriormente; a contagem de mídias continua desconhecida.
- **Conteúdos novos sem conflitos:** incluir como sugestão no plano as fotos/vídeos analisados sem correspondência conhecida, suspeita de versão ou problemas detectados. Caio revisa o resumo antes de executar. A sugestão não inicia cópia nem é aprovação individual definitiva; exceções e cobertura continuam explícitas.
- **Revisão com fontes desconectadas:** Caio não precisa revisar com os discos desconectados. Não desenvolver cache de prévias ampliadas como requisito para revisão offline. O catálogo local continua lembrando fontes, metadados, hashes e decisões; uma comparação visual que exija o arquivo indisponível aguarda reconexão. Isso não retira o inventário de fontes offline nem impõe reconectar todos os discos para consultar correspondências de conteúdo conhecidas.

## Completude das informações: conferência em 17/11/2026

Ter documentação extensa não equivale a ter uma especificação reconciliada. O checkout mantém documentos de várias releases, regras de estabilização e propostas de evolução com níveis de implementação e aceite diferentes. A presente proposta consolida as decisões desta conversa, preservando os contratos anteriores como baseline técnica e histórica.

| Tema | O que já sabemos | O que falta e como será resolvido |
| --- | --- | --- |
| Finalidade e plataforma | Acervo pessoal de fotos/vídeos no Windows; conhecer, consolidar e preservar. | Confirmar necessidades ainda não relatadas por Caio. |
| Base de desenvolvimento | HEAD local `929801f`, correções das fases 0–1 presentes no workspace. A referência local `main` está 14 commits atrás de HEAD; essa comparação não consulta o estado remoto atual. | Consolidar a referência de implementação e conferir a integração antes de futuras entregas. |
| Dados existentes | Caio confirmou catálogo novo, sem dados pessoais de organização a migrar. | Engenharia: isolar a criação do catálogo e manter versionamento de schema para as próximas entregas. Não remover catálogos anteriores. |
| Catálogo independente | Necessário para o mapa abrir sem o disco mestre. Caio confirmou uso em um único computador Windows. | Engenharia: especificar autoridade local, snapshots, recuperação e versão. Edição concorrente entre computadores fica fora deste ciclo. |
| Inventário global | Existem fontes e inventário por fonte. | Engenharia: cobertura por execução, identidade/reconexão, sobreposição de raízes e comparação entre conteúdos não consolidados. |
| Versões e burst | Preservar originais/edições relevantes; reduções redundantes sujeitas à decisão. Burst preserva todas as capturas, com capa escolhível. RAW+JPEG preservados como conjunto. Edições sem identificação ficam pendentes. Vídeo limitado a cópias/recompressões completas. | Especificar evidências, sinais de edição, agrupamento de sequência, associação RAW+JPEG e comparação de vídeo sem busca de trechos. Mídias com movimento têm presença incerta; não assumir reprodução solicitada. Gestão de projetos Adobe fora deste ciclo. |
| Datas | Usar modificação como estimativa sem captura confiável. Caio não se lembra de corrigir datas manualmente no Fotos. | Engenharia: manter proveniência/valores, explicitar estimativa e definir precedência/conflitos sem inferir que nenhuma correção existe. Não sobrescrever correções humanas. |
| Takeout e auxiliares | Caio aceita produzir a exportação e quer importar arquivos/datas, reorganizando álbuns depois; não há adaptador específico implementado no fluxo atual. | Engenharia: associação mídia/JSON, partes de exportação, datas, proveniência e conflitos. Sem recriação automática dos álbuns de origem. Levantar formatos durante inventário autorizado; a exportação não consulta o estado remoto atual. |
| Capacidade | Primeiro destino de 1 TB; Caio permite múltiplos discos centrais. | Medir conteúdo único, versões escolhidas, número de itens, maiores arquivos e espaço livre por destino; definir alocação. A documentação vigente estabelece até 100 mil mídias e 64 GiB por arquivo; volume total não prova esses limites. |
| Proteção e limpeza | Limpeza manual; acervo físico + réplica na nuvem conduzida pelo Lumina em pastas comuns. Capacidade informada de 400 GB com 185 GB no Fotos; Drive restrito aos novos envios gerenciados. | Especificar reserva, retenção, evidência remota por conteúdo, atualidade das verificações, recuperação e impedimentos no relatório. Não equiparar redundância no Takeout a identificação operacional de um item para excluir no Fotos. |
| Uso futuro | Caio confirmou importações por conexão de cartão, HD ou pasta. | Engenharia: atualização incremental, detecção de alterações e repetição idempotente. Não ampliar para sincronização automática entre serviços/dispositivos. |
| Aceite | Testes locais e evidências existem; parte da homologação real segue pendente nos registros. | Engenharia: critérios de cada jornada e preservação de dados no upgrade. Diferenciar teste automatizado, medição de escala e aceite do usuário. |

## Modo de trabalho: desenho operacional proposto

As escolhas de produto acima foram confirmadas por Caio. Os pontos abaixo são a proposta de engenharia que as torna concreta; não descrevem funcionalidades já entregues.

### Primeiro uso e primeiro inventário

Criar um catálogo novo no armazenamento local do computador. Cadastrar fontes e escolher quais analisar. O disco principal de 1 TB pode ser configurado como destino, mas sua disponibilidade não será pré-condição para consultar ou atualizar o mapa das outras fontes.

A análise separa enumeração, confirmação de conteúdo, extração de metadados e geração de derivados. O mapa aparece progressivamente; totais indicam o grau de confirmação. O primeiro contato com uma fonte exige descobrir seus itens; hashes e derivados ainda inexistentes entram em filas limitadas.

### Reentrada de uma fonte: comportamento incremental

Reconhecer a fonte por identidade persistente e localização relativa, tratando mudança de montagem/letra de unidade. Se houver ambiguidade, solicitar reconexão explícita; não juntar duas fontes apenas porque compartilham uma letra ou nome.

| Observação na atualização | Trabalho proposto |
| --- | --- |
| Arquivo já conhecido com atributos inalterados | Reutilizar análise válida e resultados anteriores, preservando a data da evidência. |
| Novo arquivo | Registrar observação, confirmar conteúdo, buscar correspondências e extrair o que falta. |
| Arquivo alterado | Invalidar a análise correspondente, confirmar novamente e atualizar somente relações afetadas. |
| Mesmo conteúdo em outro local | Acrescentar ocorrência/proveniência; reaproveitar metadados e derivados aplicáveis. Se houver decisão explícita de não incluir, mantê-la para cópias binariamente idênticas sem apresentar a mesma escolha como nova pendência; permitir reconsiderar. |
| Apenas JSON/XMP associado mudou | Reavaliar os metadados auxiliares e conflitos sem exigir regenerar todo preview ou hash da mídia. |
| Fonte offline ou região sem leitura | Manter a última observação com disponibilidade/cobertura explícitas. |
| Item não encontrado em região percorrida integralmente | Registrar ausência observada nessa execução; não inferir se foi apagado ou movido. |

Tamanho e data de modificação ajudam a escolher o que reprocessar, mas não provam que os bytes permanecem iguais. A reutilização desse cache será distinguida de nova verificação de integridade. Haverá caminho para conferir novamente, e operações de cópia e relatórios críticos revalidarão as evidências necessárias.

A enumeração de diretórios pode continuar necessária em uma atualização. Incrementalidade significa evitar repetir hash, metadados, comparação, cópia e derivados sem necessidade; não promete descobrir alterações sem consultar o dispositivo.

### Comparação incremental em camadas

1. Buscar candidatos por atributos baratos e índices. Nome e tamanho não confirmam duplicidade.
2. Confirmar conteúdo exato por SHA-256 completo; o domínio de comparação inclui todas as fontes conhecidas e o destino central, mesmo antes da consolidação.
3. Procurar possíveis relações de versões usando metadados e assinaturas visuais persistidas. Comparar itens novos/alterados com candidatos existentes, sem refazer todos os pares do acervo a cada entrada.
4. Separar relação confirmada de arquivo complementar, sugestão de versão e decisão de preservação. Duas imagens visualmente próximas podem ser capturas diferentes.
5. Preservar decisões humanas e registrar o conjunto de conteúdos a que se aplicaram. Novos membros ou algoritmos podem gerar revisão; não revertem silenciosamente uma escolha.

O dHash atual e seus sinais de nitidez/exposição são ponto de partida para fotos, não um classificador universal de original, edição ou qualidade. Recompressões, recortes, RAW+JPEG e mídias compostas precisam de regras próprias. RAW+JPEG serão associados/preservados como conjunto, conforme escolha de Caio. Para vídeo, propor duração e assinaturas de quadros em várias posições, com limites e critérios revisáveis para cópias/recompressões do vídeo completo; não incluir busca de trechos contidos em vídeos maiores. Diferenças de áudio, montagem ou conteúdo relevante devem manter distinção/revisão, sem inferir redundância apenas por alguns quadros semelhantes. Isso é uma implementação nova sobre o FFmpeg, não uma capacidade já presente do comparador atual.

### Índices do banco, busca e índice visual

Manter SQLite e consultas preparadas. O código atual já possui índices por hash/tamanho, fontes/ocorrências, datas, tipo, proteção, tags e álbuns; possui FTS5 para campos de busca e tabelas/indexação por bandas para assinaturas visuais.

O modelo novo adapta esse conjunto ao conteúdo ainda não consolidado:

| Consulta recorrente | Índice/estrutura propostos |
| --- | --- |
| Reencontrar arquivo em uma fonte | Chave única de fonte + caminho relativo normalizado. |
| Identificar conteúdo já conhecido | Hash completo com unicidade na identidade de conteúdo; índice de tamanho para candidatos. |
| Saber onde está um conteúdo | Índice de conteúdo + ocorrências e estado de presença. |
| Atualizar o que ficou pendente | Índices de fonte/execução/estado e fila por etapa/estado/prioridade. |
| Navegar e filtrar | Índices compostos ligados aos filtros e ordenações efetivamente usados; paginação por cursor. |
| Buscar texto | Reutilizar o mecanismo catalogado de busca, estendido aos novos itens. |
| Encontrar possíveis versões | Assinaturas visuais versionadas e recuperação de candidatos, evitando carregar todo o catálogo para cada consulta. |

Índice de banco acelera acesso aos registros. Índice visual é um conjunto de características usado para encontrar candidatos semelhantes. Um não substitui o outro, e nenhum substitui verificação de conteúdo exato.

Conferir o plano das consultas (`EXPLAIN QUERY PLAN`) e medir latência com datasets controlados. Criar índices conforme consultas concretas, pois também custam espaço e escrita. Limitar páginas mantidas na interface e lotes de processamento; virtualizar a tela sozinha não limita a memória dos dados.

### Ferramentas e resultados derivados

| Responsabilidade | Escolha proposta |
| --- | --- |
| Integridade e duplicatas exatas | Manter SHA-256 e o motor Rust atual. |
| Metadados de fotos, RAW e EXIF | Manter ExifTool, incluindo o processamento em lotes existente. |
| Informações técnicas de vídeo | Manter FFprobe. |
| Previews, miniaturas e quadros de vídeo | Manter FFmpeg e o pipeline existente, com suporte/limites por formato. |
| Comparação de fotos | Reaproveitar a assinatura atual onde aplicável e ampliar a seleção/validação de candidatos. |
| Relações e versões de vídeo | Novo módulo para cópias/recompressões completas, usando duração e quadros extraídos pelo pipeline. Busca de trechos fora deste ciclo. |
| Exportação Google Fotos | Novo adaptador Takeout para mídia e JSON; não basta apenas executar ExifTool. |

O desenho base não depende de incorporar o Czkawka como outro motor completo. Ele continua uma referência de implementação. Uma mudança dessa decisão deverá explicar a vantagem, compatibilidade e impacto de dependências.

Persistir a versão do extrator/algoritmo junto aos resultados relevantes. Conteúdo e observações, metadados extraídos, overrides do usuário, assinaturas e decisões são estados diferentes. Atualizar um extrator invalida o resultado derivado afetado; não apaga as escolhas humanas nem exige refazer todo o acervo. Fontes offline ficam pendentes quando a recomputação exigir o original.

### Revisão, plano e execução incremental

Em cada sessão, mostrar os itens novos/alterados, cópias já conhecidas e grupos que precisam de decisão. As sugestões apresentam motivos e permitem aprovação em lote com ajuste por grupo, conforme escolha de Caio. Itens resolvidos podem ser centralizados enquanto grupos duvidosos continuam pendentes. Repetir a análise não cria outra cópia central. O plano inclui somente conteúdos selecionados que ainda não têm cópia válida no destino, além de operações necessárias para reparar cópias inválidas.

**Resumo do plano — decisão confirmada:** começar pela visão por fonte: o que entra no acervo, o que já existe e o que fica pendente. Destinos, capacidade e detalhes por arquivo continuam acessíveis. Ocorrências em várias fontes não multiplicam os conteúdos nem os bytes de cópia necessários.

**Detalhe e comparação — decisões confirmadas:** uma miniatura por versão, quantidade de cópias idênticas e locais expansíveis; a comparação de fotos abre lado a lado, com zoom e movimento sincronizados. Igualdade visual não basta para colapsar versões como ocorrências idênticas. Especificar os limites das prévias e da correspondência entre regiões de imagens recortadas; sincronizar navegação não implica alinhamento automático.

**Falso agrupamento — decisão confirmada em 20/11/2026:** permitir separar capturas na própria revisão e lembrar a correção nas próximas análises, com reconsideração disponível. A correção trata a relação entre conteúdos diferentes; não divide cópias binariamente idênticas em conteúdos distintos. Proposta de contrato: registrar a relação rejeitada e sua revisão por identidade de conteúdo, não apenas pelo caminho, evitando reagrupar silenciosamente o mesmo par, inclusive por relações intermediárias. Novas evidências podem motivar uma proposta explicada. A separação exige reavaliar planos e metadados/organização associados ao grupo, sem apagar cópias nem atribuir automaticamente a todas as capturas informações cuja aplicação ficou ambígua.

**Vínculo manual — decisão confirmada em 20/11/2026:** permitir selecionar original e edição que o Lumina deixou separados e vinculá-los como versões da mesma captura, com histórico e possibilidade de desfazer. O vínculo expressa a decisão humana, não igualdade binária nem escolha de preservação. Proposta de contrato: manter identidade, ocorrências e evidências de cada conteúdo; registrar autoria/origem manual da relação e reavaliar os planos afetados. Explicitar conflitos de organização, metadados, capa ou relações anteriores, inclusive separação previamente confirmada, sem mesclar silenciosamente informações nem executar cópias ou remoções. Desfazer o vínculo respeita as decisões posteriores e os resultados físicos existentes.

**Lotes de revisão — decisão confirmada:** dentro da fonte escolhida, separar sugestões por motivo, como cópias idênticas, reduções redundantes e possíveis edições, mantendo ajuste por grupo. Possíveis edições não resolvidas continuam pendentes; a organização por motivo não substitui evidência nem mistura automaticamente a fila incerta com aprovações resolvidas.

**Reconsideração — decisão confirmada:** oferecer “Desfazer” para decisões recentes e um histórico para consultar e revisar escolhas antigas. Isso não depende de restaurar todo o catálogo. Proposta de especificação: registrar a nova revisão sem apagar a história e explicar os efeitos sobre planos pendentes ou em execução, considerando decisões posteriores e resultados já realizados. Rever uma escolha não apaga cópias físicas/remotas nem recupera arquivos que Caio tenha excluído manualmente; operações adicionais exigem as etapas de plano e aprovação aplicáveis.

Persistir plano, itens, revisão da evidência e resultados. Revalidar fonte, disponibilidade, espaço e identidade de conteúdo na execução. O motor existente copia para temporário, verifica e promove. Ao parar, retomar a partir das etapas persistidas. Mudanças no conteúdo invalidam as partes afetadas do plano, sem reiniciar os itens já concluídos e conferidos.

Um item novo pode alterar um grupo antigo: por exemplo, chegar o original em alta resolução de uma redução já centralizada. Caio espera que a versão com melhores atributos substitua a reduzida como versão preservada/preferida e confirmou proposta explicada com aprovação individual ou em lote. Especificar a comparação e a promoção separadas da remoção física: após aprovação, centralizar/verificar a nova versão, conferir sua proteção, registrar a transição e tratar a antiga conforme a política manual de exclusão vigente. Não prometer ganho de espaço imediato nem sobrescrever os bytes antigos antes de concluir a nova preservação.

### Operação e falhas

**Falhas isoladas — decisão confirmada:** continuar os itens independentes de um plano aprovado e reunir os problemas para resolução posterior. Bloquear o item afetado e as operações que dependam dele. Uma falha compartilhada de destino ou outra pré-condição comum pode impedir vários itens; continuar não significa ignorar dependências nem declarar conclusão integral.

Os trabalhos continuam duráveis, com pausa, cancelamento, leases e retomada. As telas observam o trabalho e podem ser fechadas sem apagá-lo. Caio confirmou que o X da janela deve manter o aplicativo e suas tarefas na bandeja, com opção explícita de sair. Reabrir a janela reconstrói o acompanhamento a partir do catálogo; sair encerra o processo de forma controlada e a próxima abertura reconcilia o trabalho persistido. Não confundir continuidade na bandeja com execução durante suspensão/desligamento do computador. A integração nativa de bandeja/fechamento precisa ser implementada; o código atual trata saída com cancelamento/shutdown.

Usar orçamento comum de I/O, subprocessos e memória; navegação tem prioridade sobre derivados de fundo. Aumentar número de núcleos ou processos não será a estratégia automática para acelerar um HD lento. Original permanece somente leitura; preview falho não equivale a arquivo perdido.

Caio confirmou alternância entre modo discreto e intenso. A proposta ajusta concorrência/prioridade e escalonamento sem recriar o trabalho ou trocar silenciosamente algoritmos/garantias de verificação. Respeitar limites por dispositivo, disponibilidade de recursos e tratamento de limites/rede na nuvem. A mudança de perfil deve aparecer no acompanhamento e entrar em vigor nos pontos seguros das operações, preservando a conclusão das unidades em andamento.

A preservação com alerta de mídia suspeita é um fluxo de exceção novo a especificar, não um enfraquecimento silencioso da validação atual. Registrar separadamente legibilidade, hash, cópia verificada, resultado da validação de mídia e limitações do validador. Sugerir cópia dos bytes integralmente legíveis com seu diagnóstico e procurar alternativas relacionadas. Uma alternativa com bytes diferentes pode ser candidata saudável da mesma captura, mas não uma cópia exata confirmada por hash; sua substituição segue a aprovação de versões. Preservar uma mídia suspeita não resolve automaticamente a pendência no roteiro de limpeza.

### Rotina após a centralização inicial

Conectar cartão/HD ou escolher pasta → atualizar a fonte → analisar somente o necessário → revisar novidades e grupos afetados → executar o lote escolhido → consultar resultado e relatório.

**Reconexão de cartão conhecido — decisão confirmada em 20/11/2026:** reconhecer a conexão, apresentar o cartão e aguardar o clique em “Atualizar análise”; não iniciar automaticamente a enumeração/análise das pastas cadastradas ao reconectar. A tela mostra o escopo e o histórico conhecido, sem tratar resultados antigos como uma análise atual. Após o comando, aplicar o processamento incremental e a cobertura já definidos. Reconhecer presença não equivale a comprovar identidade após formatação; ambiguidades continuam exigindo reconciliação. Esta resposta não escolhe uma política automática para outros tipos de fonte.

O relatório de limpeza manual diferencia cópia idêntica centralizada, versão dispensada por decisão e item sem evidência suficiente. Registra condições, destinos e data da conferência, inclusive proteção remota ausente. Por esclarecimento de Caio, prontidão exige cópia central e evidência da réplica na nuvem, além das pré-condições aplicáveis ao item; não exige obrigatoriamente um segundo disco físico. Para uma versão diferente dispensada, a decisão explícita de não preservá-la não pode ser apresentada como prova de que seus bytes possuem uma cópia idêntica. A limpeza manual pode ser observada numa atualização posterior da fonte. O Lumina não executa remoção e não muda automaticamente a política para sincronização bidirecional.

### Proteção na nuvem: Google Drive como alternativa autorizada

O aplicativo atual verifica arquivos em uma réplica local. A apresentação de nuvem desconhecida não é uma integração com o serviço remoto. O novo objetivo exige separar estados de cópia física, envio, presença remota, integridade conferida e recuperação, com identificador remoto, evidência, escopo e data.

A preferência inicial foi Google Fotos, com envio/acompanhamento/conferência pelo Lumina. Caio depois autorizou Drive caso Fotos não atenda. A API do Fotos permite envio, mas o download de imagens pela API remove metadados de localização e o de vídeos entrega uma versão transcodificada. Portanto, presença remota ou estado READY não sustentam uma garantia geral de recuperação dos mesmos bytes originais. Essa limitação da API não significa afirmar que o serviço nunca armazena originais. [Acesso às mídias no Google Fotos](https://developers.google.com/photos/library/guides/access-media-items).

O Drive é a escolha da proposta para a réplica verificável: admite armazenamento de arquivos binários, upload retomável, download do conteúdo e campo SHA-256 quando disponível. Isso permite preservar também arquivos auxiliares e snapshots consistentes do catálogo. O campo remoto não é garantido em todos os casos: sua ausência não pode ser tratada como sucesso de integridade. [Campos de arquivo](https://developers.google.com/workspace/drive/api/reference/rest/v3/files), [upload retomável](https://developers.google.com/workspace/drive/api/guides/manage-uploads), [download](https://developers.google.com/workspace/drive/api/guides/manage-downloads).

Fluxo proposto, ainda não implementado:

1. Conectar a conta por OAuth, com permissões limitadas aos arquivos gerenciados/explicitamente autorizados quando suficientes. Credenciais ficam em armazenamento seguro, separadas do catálogo exportável. [Escopos do Drive](https://developers.google.com/workspace/drive/api/guides/api-specific-auth).
2. Após a ação separada de Caio para iniciar proteção, planejar capacidade remota e enviar somente conteúdos preservados ainda sem réplica válida, mais auxiliares necessários, snapshots do catálogo e exportação independente conforme o contrato de recuperação. A conclusão da cópia física deixa esses conteúdos aguardando envio; não dispara upload automaticamente. Persistir sessão de upload, progresso e identificação remota; reconciliar resultados após falhas antes de tentar criar outro objeto.
3. Conferir tamanho e SHA-256 informado pelo Drive contra a identidade local do conteúdo, quando disponível. Se faltar checksum confiável, baixar o conteúdo e calcular SHA-256 ou manter verificação pendente. Registrar método, identificador/versão remota e data da evidência. Um hash local apenas anexado como propriedade não é verificação independente.
4. Distinguir envio concluído, integridade conferida por checksum e recuperação conferida por download/restauração. Definir a periodicidade e cobertura das verificações posteriores; testes de recuperação por amostragem não equivalem à releitura de todos os objetos.
5. Indicar prontidão para exclusão manual somente após as condições do item e as evidências central/remota exigidas. A falta de espaço ou de conferência afeta os itens pendentes e não transforma envio em proteção confirmada.

Autenticação, interrupções de rede, espaço remoto, retomada e retenção entram no contrato dessa camada. O desenho não presume sincronização bidirecional nem propagação automática de exclusões. Caio escolheu pastas comuns, com arquivos acessíveis sem o Lumina; o destino não será um repositório cifrado opaco como formato único da réplica. A proposta não inclui um segundo conector de envio ao Google Fotos; a entrada por Takeout continua independente.

A integração inicial considera uma única conta Google, conforme esclarecimento de Caio. Múltiplos discos físicos continuam no escopo, mas não implicam múltiplas contas de nuvem. Mostrar por conteúdo centralizado a distinção entre aguardando início de envio, upload em andamento, enviado aguardando conferência e evidência remota conferida.

**Prioridade com capacidade insuficiente — decisão confirmada:** sugerir primeiro o conteúdo das fontes que Caio quer liberar, com revisão da seleção antes do envio. Não iniciar automaticamente nem escolher itens silenciosamente para caber na cota. Contar cada conteúdo uma vez, mostrando quando sua proteção atende ocorrências em várias fontes e quais pendências continuam impedindo a liberação. A decisão sobre contratar mais espaço permanece adiada até medir o volume real.

A exportação independente deve permitir consultar a organização sem depender da execução do aplicativo. Proposta: representação estruturada em formato aberto/versionado e relatório legível, ambos extraídos de uma revisão consistente do catálogo, com datas, identidades e estados explícitos. Definir filtros/escopo de exportação e associação com os originais disponíveis em pastas. Preservar a proveniência e as ressalvas de saúde/pendência dos arquivos; os metadados reunidos no catálogo não devem parecer gravações efetuadas no original. Não incluir tokens de autenticação. Essa exportação não oferece por si só recuperação automática do estado operacional nem conferência atual dos arquivos.

Caio informou 400 GB com 185 GB usados e esclareceu que esse conteúdo está no Google Fotos. A estimativa inicial é 215 GB livres se os valores forem capacidade total e uso da mesma cota, sem outros usos adicionais. O armazenamento do Google é compartilhado entre serviços; é necessário consultar a cota efetiva antes de planejar uploads. Enviar ao Drive não reaproveita automaticamente o espaço ocupado no Fotos: durante a coexistência, a nova réplica consome espaço adicional. Arquivos na lixeira ainda podem ocupar espaço, e uma estimativa de duplicatas não aumenta a capacidade disponível até a liberação ser efetiva. [Armazenamento Google](https://support.google.com/drive/answer/6374270?hl=pt-BR), [consulta de cota pela API](https://developers.google.com/workspace/drive/api/reference/rest/v3/about).

O planejamento deve separar bytes preservados, bytes com réplica já comprovada, bytes a enviar e déficit de espaço. Caio prefere decidir sobre capacidade adicional somente depois de ver o volume real; não assumir contratação nem redução definitiva da cobertura. A capacidade física de 1 TB não implica que a nuvem comporte todo o acervo. Se faltar espaço, os itens ainda sem réplica continuam pendentes de proteção; centralização dos demais pode prosseguir conforme a escolha anterior. Uma cópia remota existente só reduz bytes a enviar após identidade, acesso e integridade serem conferidos.

Caio decidiu limitar o conector Drive aos novos envios e sua conferência. Não incluir inventário/deduplicação do conteúdo preexistente de toda a conta. A reconciliação dos objetos criados pelo Lumina continua no escopo e é diferente de analisar arquivos arbitrários do usuário. O escopo por arquivo da API não implica acesso irrestrito ao conteúdo preexistente. [Escopos do Drive](https://developers.google.com/workspace/drive/api/guides/api-specific-auth).

Para o acervo atual no Fotos, Caio aceita produzir um Takeout. A proposta mantém a entrada por pasta extraída e análise cruzada com as demais fontes. O Takeout é uma exportação: não apaga o conteúdo remoto, não oferece por si só verificação atual da conta e não garante correspondência operacional inequívoca para excluir um item na interface do Fotos. Duplicatas na exportação podem decorrer também da organização exportada; não devem ser apresentadas automaticamente como duplicatas distintas ocupando espaço no serviço. A exclusão manual no Fotos e seu eventual abandono ainda não foram definidos. [Exportação dos dados Google](https://support.google.com/accounts/answer/3024190?hl=pt-BR).

Há componentes externos estudados: a documentação do rclone oferece conferência por tamanho/hash e leitura remota quando o provedor não fornece hashes; restic documenta repositórios de backup locais e remotos. Isso não decide uma dependência nem garante o mesmo tipo de hash em todos os serviços. Restic permanece referência de proteção/recuperação, não a escolha do formato principal, diante da decisão por arquivos diretamente acessíveis. [Conferência rclone](https://rclone.org/commands/rclone_check/), [repositórios restic](https://restic.readthedocs.io/en/stable/030_preparing_a_new_repo.html).

### Efeito das últimas respostas no escopo

Catálogo novo retira deste início a exigência de conversão de dados pessoais antigos. Entrada por cartão/HD/pasta mantém a rotina incremental e deixa fora conectores de ingestão contínua, serviço de monitoramento permanente e aplicativo móvel. As principais mudanças são inventário global, modelo de conteúdo/localização, relações de versões, Takeout, plano transversal, múltiplos destinos centrais e proteção remota verificável. Índices, cache, filas e ferramentas atuais são parte do reaproveitamento, com adaptação aos novos contratos.

## Pendências remanescentes

O desenho geral tem uma direção consolidada, mas ainda não é uma especificação completa nem um aceite integral. Distribuição sugerida pelo Lumina e aprovada por Caio está confirmada, assim como cópia física + nuvem conduzida pelo Lumina. Drive é adotado pela proposta, em pastas comuns, limitado aos novos envios gerenciados. Os 185 GB informados estão no Google Fotos e Caio aceita produzir um Takeout. Retenção, atualização das evidências e recuperação precisam de detalhamento. Caio esclareceu a preocupação geral pendente: UX, principalmente usabilidade da tomada de decisão sobre cópias e versões. A próxima discussão deve avaliar a proposta específica de revisão e seus fluxos, sem voltar a presumir que a lacuna principal seja o conector de nuvem. As opções sugeridas não equivalem a respostas de Caio.

Detalhar schema, transições, critérios de comparação, precedência de metadados, invalidação e aceites é trabalho de especificação de engenharia. Limiares heurísticos e desempenho precisam de verificação durante a implementação, sem uma etapa separada de piloto. A quantidade de conteúdo e a capacidade livre serão resultados do inventário autorizado.

Quantidade de duplicatas, economia de espaço e tempo de processamento são resultados a medir; não são informações que Caio precisa estimar para que possamos definir o produto. As decisões técnicas pendentes serão desenvolvidas a partir do código e dos contratos, sem transferir essa responsabilidade para o usuário.

### Separação entre preferências, especificação e dados a medir

As decisões registradas já permitem detalhar a jornada completa sem exigir uma nova rodada de preferências para cada campo ou algoritmo. Isso não significa que a especificação esteja pronta ou que todo o desenho esteja aprovado.

| Natureza | Próximo tratamento |
| --- | --- |
| Preferência de Biblioteca respondida | Mostrar o acervo centralizado por padrão; o inventário completo continua acessível por Fontes/revisão. Não perguntar novamente como se essa escolha permanecesse aberta. |
| Situações de uso respondidas | Papel futuro do Fotos permanece aberto por escolha de Caio. Organização será pelo Lumina, mantendo os arquivos estáveis. A descoberta de versão superior deve atualizar a versão preservada/preferida. |
| Substituição respondida | Apresentar proposta explicada e obter aprovação individual ou em lote. Não voltar a perguntar sobre automação como se essa decisão continuasse aberta. |
| Decisão explicitamente adiada | Capacidade adicional de nuvem: apresentar medição real antes de voltar a perguntar. |
| Responsabilidade de engenharia | Detalhar estados, schema/índices, precedência de metadados, evidências de comparação/burst, invalidação, filas, bandeja e verificação/recuperação remota. Explicar compromissos ao usuário quando afetarem sua experiência. |
| Evidência ainda a obter | Volumes físicos/contagem de mídias, formatos presentes, conteúdo único, maiores arquivos, espaço livre e comportamento em escala; dependem de datasets controlados e de inventário de fontes quando indicado pelo usuário. Não iniciar varredura de dados pessoais para preencher essas lacunas nesta discussão. |
| Próxima avaliação de UX | A proposta específica agora descreve a jornada completa por fonte e o resumo de aprovação. Os exemplos fictícios de revisão individual e lote ajudam a discutir seleção, versões, burst, substituição e pendências. Execução, proteção e roteiro manual ainda exigem detalhamento de telas/contratos e validação da implementação real. |

As regras já registradas — Windows pessoal, fotos/vídeos, organização por ano/mês e nomes preservados — são usadas como premissas. Reconhecimento facial, edição de originais, compartilhamento multiusuário e sincronização irrestrita de nuvem não integram esta proposta.
