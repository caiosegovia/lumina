# Revisão de UX do Lumina — recuperação da experiência

07/12/2026 · código/release auditados: `daa0034`, `v0.30.0-beta.2`. Referência anterior: `v0.30.0-beta.1` (`929801f`) e o fluxo 0.29.1 documentado como homologado. Situação: UX da beta.2 rejeitada pelo usuário; homologação pessoal suspensa. Testes técnicos aprovados não constituem aceite de experiência.

## Conclusão

A regressão principal é a substituição da estrutura do produto por uma segunda aplicação organizada em torno do catálogo global. A nova experiência apresenta armazenamento, entidades e etapas técnicas antes de permitir reconhecer, percorrer e organizar as próprias mídias. Preserva operações de integridade, mas perde continuidade, hierarquia, previsibilidade e familiaridade. Há regressões funcionais de interação reproduzíveis, além de regressão visual.

O produto anterior oferecia navegação estável, uma ação de entrada reconhecível, biblioteca com miniaturas em destaque, busca compacta, filtros progressivos, modos de visualização e um percurso de importação acompanhado. Não era perfeito: exigia decisões de destino/réplica cedo, tinha limites no inventário distribuído e precisava de correções de recuperação e acessibilidade. A recuperação deve combinar essas qualidades de interação com a capacidade nova de conhecer fontes antes de copiar.

O problema não será resolvido reorganizando as seis abas atuais ou acrescentando explicações. A unidade de trabalho deve ser a intenção e o conjunto de mídias em andamento, com contexto persistente e próxima ação explícita.

## Como a revisão foi feita e seus limites

- Leitura da entrada, Biblioteca, galeria anterior, revisão, cópia, proteção, execução em segundo plano, avisos e contratos históricos de produto.
- Comparação da implementação anterior pelo Git e das capturas históricas. A captura antiga da Biblioteca usa dados demonstrativos; não é medição comparativa de desempenho nem prova de preview real.
- Percurso novo no executável distribuído da beta.2, em WebView2, com perfil de QA novo e somente dois PNGs sintéticos: entrada → criar catálogo → cadastrar pasta → analisar → Biblioteca → revisão → cópia → proteção → retornar à busca → reabrir.
- O percurso começou em 1400×900. Capturas são de página inteira; sua altura não representa o tamanho da janela. Após posicionar a viewport via CDP, não foi feita calibração de escala física do monitor.
- Não foram abertos catálogos pessoais nem executadas cópias, restauros, limpeza ou operações Google neste percurso de UX.
- Classes de evidência: **O** = observado nesta execução; **C** = confirmado no código/contrato; **H** = hipótese que precisa de validação de uso. Nenhuma hipótese abaixo é apresentada como opinião nova do usuário.

Evidências locais originais estão em `artifacts/ux-review-2026-12-07/`. As oito capturas sintéticas e o resumo reproduzível acompanham [evidence](evidence/). O roteiro de execução dessa pasta é local e não se conecta a contas externas.

## O que havia de bom e precisa voltar

| Qualidade anterior | Evidência | Por que funcionava | O que recuperar |
| --- | --- | --- | --- |
| Estrutura global persistente | `src/App.tsx`, `nav`, estrutura de `LegacyApp`; captura histórica da Biblioteca | A pessoa reconhecia o lugar em que estava sem reaprender a aplicação | Uma estrutura comum para Biblioteca, Fontes, Atividade e Proteção, preservada em toda a jornada |
| Entrada principal distinguível | Botão `Nova importação`, `ImportWizard` | Havia um início claro para trazer novos arquivos | Ação `Adicionar fotos`, com análise inicial e destino solicitado quando houver intenção de copiar |
| Conteúdo como foco | `DESIGN-0.15-GALLERY.md`; `Gallery.tsx`, grade/lista e inspetor | Fotos e vídeos ocupavam o centro do trabalho | Miniaturas grandes, densidade ajustável, seleção separada da abertura e detalhes contextuais |
| Busca progressiva | `GallerySearch`, filtros, agrupamento e visões em `Gallery.tsx` | Uma pergunta simples não exigia preencher um formulário | Busca única, chips de filtros ativos e filtros avançados sob demanda |
| Continuidade de navegação | Estado `session` da galeria; inspetor e visualizador | Consultar um detalhe não obrigava reconstruir a consulta | Preservar fonte, busca, filtros, item, posição, seleção e tarefa ao navegar |
| Trabalhos com identidade | `ActivityCenter.tsx`, `openJob`, `ImportWizard.hydrate` | Era possível relacionar andamento a uma operação e voltar a ela | Atividade global com abertura no contexto e resultado da tarefa |
| Linguagem visual consistente | `FRONTEND-REVIEW-0.30.md`, tokens e sidebar | Orientação espacial, peso visual e marca já tinham continuidade | Inter, superfícies quentes, verde profundo na navegação e destaque contido para ação/seleção |
| Correções já conquistadas | Review 0.30 e entrega fases 0–1 | Busca, janela pequena, temas, foco e recuperação haviam recebido atenção | Tratar esses comportamentos como requisitos de regressão, inclusive no novo catálogo |

Isso não equivale a copiar a aplicação antiga inteira. Nove destinos de navegação, configurações iniciais de réplica, linguagem de acervo mestre e limites antigos também devem ser reavaliados. A qualidade deve ser preservada por comportamento, e não pelo número de seções.

## Evidências diretas da ruptura

1. **A entrada troca de produto silenciosamente.** `App.tsx` seleciona `global` quando existe catálogo. `GlobalSources` recebe `back` apenas quando ainda não há catálogo. Depois da criação e reabertura não há botão visível `Voltar` nem a navegação anterior. Os dados legados não são apagados por esse código; seu acesso deixa de ser oferecido nessa estrutura. **O+C.**
2. **Análise com sucesso resulta em Biblioteca vazia.** O panorama mostra uma fonte e dois conteúdos, enquanto a Biblioteca não mostra nenhuma captura. `GlobalLibrary` consulta o acervo centralizado, e a consulta em `global_catalog/library_view.rs` depende de versões preservadas com cópia em `archive_files`. É uma regra coerente de armazenamento comunicada como fracasso de descoberta. **O+C.** [Captura](evidence/05-scanned-library-empty.png).
3. **A revisão começa abaixo do conteúdo operacional.** O primeiro item sintético aparece em aproximadamente `y=900` no estado auditado, depois de marca, controles de bandeja, avisos, quatro contadores, nome/caminho da fonte, estado da análise, explicação, categoria da fonte e três linhas de navegação/modos/filtros. O valor exato está em `observations.json`; não é uma média. **O.** [Captura](evidence/06-review.png).
4. **Busca não sobrevive à navegação.** Digitar `original`, buscar, abrir revisão e voltar à Biblioteca devolve o campo vazio. `GlobalLibrary` remonta por condição de `view`, e seus filtros são `useState` locais. **O+C.**
5. **Proteção concentra intenções diferentes numa página extensa.** O documento renderizado chegou a 3860 px no estado vazio auditado: backups, exportação, conferência de pacote, agendamento, restauração, adoção, integridade e configuração Google. **O+C.** [Captura](evidence/08-protection.png).

## Inventário priorizado de regressões

P0 bloqueia uma jornada básica ou acesso a trabalho existente. P1 impede fluidez/confiança e deve ser resolvido antes de novo aceite. P2 melhora consistência e eficiência. A prioridade é de UX; não declara perda de dados.

| ID | Prioridade / evidência | Problema e efeito | Decisão de correção | Fonte |
| --- | --- | --- | --- | --- |
| UX01 | P0 · O+C | Criar catálogo muda a entrada permanente e remove o caminho visível para o fluxo anterior | Estrutura única e acesso explícito aos dados existentes; nenhuma fusão silenciosa de catálogos | `App.tsx:91`, `:108` |
| UX02 | P0 · O+C | Analisar arquivos não oferece conteúdo na Biblioteca padrão | Resultado visual imediato na fonte; acesso global aos itens conhecidos com estado de cópia explícito | `GlobalSources.tsx:46`, `GlobalLibrary.tsx:53`, `global_catalog/library_view.rs` |
| UX03 | P1 · O+C | Usuário precisa escolher entre criar biblioteca e começar pelas fontes antes de entender a diferença | Uma entrada para adicionar fotos; destino/réplica progressivos, restauração como alternativa | `App.tsx`, `Onboarding` |
| UX04 | P1 · O+C | `Criar catálogo local` é um passo técnico sem resultado perceptível | Criar a estrutura local dentro da primeira ação de adicionar, explicando onde ficam os dados quando necessário | `GlobalSources.tsx:141` |
| UX05 | P1 · O+C | Cadastrar pasta exige outra ação chamada `Atualizar análise` até na primeira leitura | Escolher pasta → conferir escopo → `Analisar pasta`; atualização fica para fonte conhecida | `GlobalSources.tsx:168` |
| UX06 | P1 · O+C | Seis áreas equivalentes não explicam ordem, conclusão ou dependências | Espaço contínuo da fonte com resultado, pendências e ação contextual | `GlobalSources.tsx:194` |
| UX07 | P1 · O+C | A lista lateral de fontes filtra também Biblioteca, cópia e proteção sem um escopo suficientemente evidente em cada tarefa | Separar navegação de filtro; escopo sempre expresso junto à ação e ao resumo | `GlobalSources.tsx:195` |
| UX08 | P1 · O | Miniaturas só aparecem no fim da viewport de revisão | Cabeçalho compacto; estado/contadores locais; fotos no primeiro campo visual | `evidence/06-review.png` |
| UX09 | P1 · O+C | Biblioteca repete títulos e mostra todos os filtros antes do conteúdo | Um título, busca compacta, filtros progressivos, chips ativos e grade dominante | `GlobalLibrary.tsx:28`, `:35` |
| UX10 | P1 · C | A Biblioteca nova reimplementa parte da galeria e perde modos, densidade, agrupamento e visualizador integrado anterior | Reusar os padrões/componentes de galeria mediante um modelo de apresentação compatível com versões | `Gallery.tsx`, `GlobalLibrary.tsx:51` |
| UX11 | P1 · O+C | Busca/filtros/item abertos se perdem ao sair de uma área | Estado de navegação e consulta preservado por contexto; persistência durável somente do que fizer sentido | `GlobalLibrary.tsx:13`, `GlobalSources.tsx:195` |
| UX12 | P1 · C | Fonte muda e componentes com `key={sourceId}` remontam; seleção e detalhe se apagam | Preservar sessão de cada fonte e distinguir troca de escopo de reinício de tarefa | `GlobalSources.tsx:195`, `CaptureWorkspace.tsx:30` |
| UX13 | P1 · O+C | Conteúdos novos simples entram como decisões pendentes na revisão manual inicial | Mostrar lote sugerido dos simples, com resumo e aprovação explícita; exceções em fila própria | `CaptureWorkspace.tsx:19`, `:51`; contrato de 20/11 |
| UX14 | P1 · O+C | Versão, captura, conteúdo, ocorrência, preservação e acervo são exigidos como vocabulário básico | Usar fotos/vídeos, versões e cópias na interação; definições/evidência técnicas no detalhe | Textos de `GlobalSources`, `CaptureWorkspace`, `ArchiveWorkspace` |
| UX15 | P1 · C | Preservar, usar como capa, agrupar e substituir ficam próximos, com consequências distintas | Separar escolher o que copiar, relação entre versões e representação visual; prévia concreta antes de mudanças amplas | `CaptureWorkspace`, `ContentReview`, `CurationQueue` |
| UX16 | P1 · O+C | Plano sem destino tem ação indisponível; não há continuidade guiada a partir do resultado da análise | Solicitar destino no resumo de cópia e explicar impedimentos junto à ação | `ArchiveWorkspace.tsx:22` |
| UX17 | P1 · C | Plano vazio informa que é preciso voltar à revisão, sem levar diretamente à seleção correta | Atalho com fonte, pendência e consulta preservadas; nunca um beco sem saída | `ArchiveWorkspace`, estado `plan.items===0` |
| UX18 | P1 · C | Conclusão da cópia apresenta advertência sobre proteção remota sem um encerramento claro da intenção inicial | Resumo do que terminou, do que faltou, acesso à Biblioteca e próxima etapa separada | `ArchiveWorkspace`, `plan.verified>0` |
| UX19 | P1 · O+C | Bandeja, sair, perfil de processamento e avisos ocupam o topo em todas as tarefas | Atividade compacta, menu do aplicativo e preferências; aviso contextual quando necessário | `DesktopControls.tsx`, `TaskNotices.tsx` |
| UX20 | P1 · C | Avisos listam tipo/estado e pedem abrir outra área; não oferecem ligação ao trabalho específico | Cada aviso relevante abre entidade/tarefa e preserva contexto; resumo de pendências acionáveis | `TaskNotices.tsx` |
| UX21 | P1 · O+C | Proteção reúne manutenção, recuperação e configuração OAuth com o trabalho cotidiano | Resumo de cópias/proteção; configuração em preferências, recuperação por ação explícita | `GlobalProtection.tsx:24` |
| UX22 | P1 · O+C | Quatro contadores globais dominam todos os contextos e misturam histórico com cobertura atual | Resumo específico da intenção; cobertura/histórico distintos e detalhes expansíveis | `GlobalSources.tsx:148` |
| UX23 | P2 · C | Múltiplas paginações e seleções por página dificultam lotes amplos | Escopo de seleção sempre explícito; permitir lote por consulta com prévia e snapshot de revisão | `CaptureWorkspace`, `GlobalLibrary`, `CurationQueue` |
| UX24 | P2 · C | Caminhos completos, hashes e estados técnicos competem com identidade visual | Nome reconhecível na navegação; caminho completo, SHA-256 e proveniência no inspetor | `GlobalSources`, `SourceMediaDetails` |
| UX25 | P1 · H+C | Com dezenas de fontes, lista lateral e seis modos ampliam custo de localizar a pendência certa | Panorama com busca/filtros por estado e última atividade; testar cenário com várias fontes | Reavaliação histórica; implementação atual |
| UX26 | P1 · C | Roteiro pede ao usuário coordenar 15 etapas entre módulos | Transformar o percurso principal em jornada interna e avaliar tarefas completas | `ROTEIRO-TESTES-0.30-BETA.2.md` |

## Reconstrução das jornadas

### Primeiro uso

**Atual observado:** configuração inicial com duas entradas → criar catálogo → tela vazia → descobrir o botão de adicionar fonte → escolher pasta/cadastrar → atualizar análise → continuar numa Biblioteca vazia → descobrir revisão → escolher preservação → achar plano → cadastrar destino → preparar e aprovar plano.

**Proposta:** `Adicionar fotos` → escolher pasta e conferir escopo → `Analisar pasta` → resultado visual na própria fonte → conferir lote sugerido e exceções → `Copiar para o acervo` → escolher destino, se faltar → confirmar conjunto/destino → acompanhar → abrir resultado na Biblioteca.

Analisar, copiar e proteger continuam ações distintas. A criação do catálogo deixa de ser uma tarefa manual obrigatória. Nada começa a copiar somente porque uma pasta foi selecionada.

### Voltar para procurar e organizar

**Atual:** entrada depende da existência do catálogo; Biblioteca limitada ao centralizado; filtros desaparecem na navegação.

**Proposta:** voltar ao lugar anterior com consulta e posição preservadas; Biblioteca mostra os itens conhecidos, com filtros `Todas`, `No acervo`, `Só nas fontes` e `Precisam de atenção`. Cada item informa disponibilidade real. Preview em cache não é anunciado como original acessível. Mudança de significado da Biblioteca exige implementação explícita de consulta/API, não apenas alteração de texto.

### Adicionar outro cartão ou reencontrar fonte conhecida

**Atual:** escolher fonte, atualizar e coordenar áreas; escala/reaproveitamento pouco reconhecíveis no resultado.

**Proposta:** fonte reconhecida com última leitura e comando de atualização; resumo separa novos simples, cópias idênticas conhecidas, versões a revisar e falhas. Decisões válidas são reaproveitadas com proveniência; novas versões melhores viram pendência específica. Cartão reutilizado mantém histórico sem afirmar que arquivos antigos continuam presentes.

### Comparar sem perder o trabalho

**Atual:** lista, detalhe, seletor de comparação, modos, propostas e metadados espalham o percurso.

**Proposta:** abrir uma pendência a partir do resultado → comparar duas versões lado a lado com zoom/sincronização → manter ambas, escolher versões para copiar ou deixar pendente → voltar à mesma posição, seleção e resumo. Relações e escolhas anteriores continuam acessíveis. Resolução/pixels não autorizam automaticamente descartar edição ou RAW.

### Cópia longa e retorno posterior

**Proposta:** a tarefa tem nome, origem, destino e conjunto aprovado. Faixa discreta de andamento leva à atividade detalhada. Pausar, sair e reabrir preservam a tarefa; a retomada exige comando explícito. Falha de um item aparece com impacto e ação sem esconder itens independentes concluídos. Navegar não altera o conjunto aprovado.

### Proteger e eventualmente liberar espaço

**Proposta:** proteção informa cópias verificadas, dispositivo/serviço, evidência e pendências. Backup da organização aparece como item separado. Conectar Google é uma configuração opcional com estado honesto. A liberação de espaço continua uma tarefa deliberada, baseada em evidências e com relatório específico; não é passo obrigatório após cada importação e não há exclusão automática.

## Por que a regressão chegou à release

Evidências sustentam uma falha de continuidade de projeto, não apenas uma preferência estética:

- O documento `FRONTEND-REVIEW-0.30.md` mandava preservar linguagem e fluxos. O novo catálogo ganhou uma estrutura independente e uma segunda Biblioteca.
- Em [20/11](../../research/2026-11-20-reavaliacao-fluxo.md), o fluxo completo continuava em avaliação; havia preocupação explícita com coordenação de muitas fontes. O retorno positivo sobre um grupo não aprovava a jornada inteira.
- O contrato já descrevia trabalho contínuo na fonte, reaproveitamento e lotes simples sugeridos. O percurso observado começa por abas, revisão manual e entidades do catálogo.
- Smokes e auditorias verificam invocações, resultados, geometria, contraste e foco; até usam comandos nativos para preparar estados. Esse preparo é correto para testes técnicos, mas pula parte do esforço que uma pessoa teria na interface.
- Zero overflow e ausência de violações axe não demonstram boa hierarquia, compreensão de estado nem conclusão sem instrução externa.
- A publicação foi feita antes do aceite de experiência. A rejeição atual precisa invalidar o rótulo de prontidão de UX, preservando o registro dos resultados técnicos como resultados técnicos.

## Direção de solução e o que preservar

1. **Uma aplicação:** estrutura visual e navegação comuns, acesso a dados existentes e migração tratada explicitamente.
2. **Uma experiência de Biblioteca:** padrão de galeria anterior recuperado, com versões/cópias do catálogo global sem duplicar as ferramentas básicas.
3. **Fonte como contexto de trabalho:** análise, resultado, exceções, resumo e execução conectados; navegação global sempre disponível.
4. **Decisões progressivas:** conteúdo e próximo passo primeiro; detalhes técnicos e configurações quando relevantes.
5. **Revisar exceções:** simples em lote sugerido, decisões conhecidas reaproveitadas, casos incertos permanecem pendentes. Toda cópia exige aprovação concreta.
6. **Segurança com compreensão:** explicar consequência, alvo e resultado; manter hashes, revisão, invalidação de plano, retomada e operações separadas.

Especificação de navegação, componentes, estados e aceitação: [REDESENHO.md](REDESENHO.md). Proposta interativa: [proposta.html](proposta.html). A proposta usa dados fictícios e ainda não implementa o aplicativo.

**Atualização visual — estudo 02:** o usuário rejeitou as cores e o estilo da primeira proposta. O protótipo agora usa superfícies neutras, temas claro/escuro e fotografias de referência, abre na Biblioteca e concentra a seleção/cópia na fonte. Preservar a orientação espacial do produto anterior não exige manter sua paleta. A direção continua pendente de avaliação; o instalador beta.2 não contém estas mudanças. Comparação: [Biblioteca clara](evidence/proposta-biblioteca-1400.png), [Biblioteca escura](evidence/proposta-biblioteca-escura-1400.png) e [fonte em janela compacta](evidence/proposta-fonte-760.png).

## Sequência de recuperação

| Etapa | Entrega concreta | Gate antes de avançar |
| --- | --- | --- |
| A — diagnóstico | Esta comparação, evidências e regressões priorizadas | Cada problema associado ao percurso/código; hipóteses identificadas |
| B — direção demonstrável | Protótipo com primeiro uso, fonte simples, exceção, resumo/cópia e retorno à Biblioteca | Percurso inteiro compreensível; revisão de proposta, sem pedir homologação da beta.2 |
| C — estrutura e acesso | Estrutura comum e entrada/contexto persistentes, com acesso explícito aos dados anteriores | Reabrir preserva orientação e não esconde biblioteca existente |
| D — conteúdo e continuidade | Galeria recuperada, filtros/seleção/posição preservados, leitura das fontes antes da cópia | Busca e navegação tão previsíveis quanto no baseline; itens disponíveis antes da centralização |
| E — trabalho contínuo | Resultado de análise, lote sugerido, exceções, destino e aprovação no mesmo contexto | Caminho simples sem abrir módulos por conta própria; exceções não bloqueiam itens resolvidos |
| F — confiança e recuperação | Atividade acionável e proteção organizada por intenção | Retomada, falha e recuperação compreensíveis; invariantes de integridade preservados |
| G — nova candidata | Pacote com comparação visual e cenários completos executados pelo desenvolvimento | Só então convidar o usuário para uma nova rodada curta, após aceitar a proposta de fluxo |

Não há estimativa de prazo ou promessa de ganho percentual sem implementar e medir. A implementação deve ser dividida em commits revisáveis com evidência de regressão por etapa.

## Critérios de avaliação da próxima experiência

- Novo usuário encontra uma única ação principal de adicionar e vê conteúdo após a análise sem depender de cópia.
- Resultado responde no próprio contexto: o que foi encontrado, o que já era conhecido, o que pede decisão e qual o próximo passo.
- Voltar entre Biblioteca, fonte, comparação e Atividade preserva consulta, item/posição e identidade da tarefa.
- Em 1400×900 e 760×520, ao menos uma linha de mídias reais/sintéticas fica visível sem rolar cabeçalhos de administração. Densidade e escala devem ser verificadas com conteúdo representativo.
- Analisar, aprovar cópia, iniciar proteção e liberar espaço mantêm suas autorizações e evidências próprias.
- Cenários com fonte simples, duplicatas exatas, versões incertas, arquivo melhor descoberto depois, fonte offline e interrupção são avaliados como tarefas completas.
- Número de transições obrigatórias, repetições de decisão, tempo até primeira mídia e retornos perdidos são medidos; metas propostas em `REDESENHO.md` são critérios de projeto, não resultados já obtidos.
- Não declarar a UX aprovada a partir do protótipo, de testes automatizados ou de uma aprovação parcial de um componente.
