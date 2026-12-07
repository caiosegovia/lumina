# Especificação de recuperação do fluxo

Proposta de 07/12/2026, vinculada à [revisão](README.md). Não aprovada pelo usuário e não implementada no aplicativo. O [protótipo](proposta.html) permite percorrer a direção proposta; dados e operações são simulados.

## Decisão de arquitetura da experiência

Recuperar a estrutura espacial do Lumina anterior e apresentar o inventário global dentro dela. O conteúdo e a tarefa permanecem reconhecíveis mesmo quando mudam o estado da cópia ou a fonte física disponível.

Navegação proposta: **Biblioteca, Fontes, Atividade e Proteção**. Favoritos, álbuns e tags são coleções/filtros da Biblioteca. Configurações ficam em um acesso próprio. Revisar e copiar são contextos de trabalho vinculados a uma fonte ou a um conjunto explícito, acessíveis também por Atividade; deixam de ser destinos que o usuário precisa coordenar para concluir cada lote. Descobrir pode permanecer como modo de exploração da Biblioteca, conforme capacidades mantidas; não remover recursos por desaparecer um item de menu.

`Adicionar fotos` permanece visível na estrutura. A expressão inclui vídeos no texto da ação/diálogo. A escolha final do rótulo deve ser validada; `Adicionar fotos e vídeos` é a alternativa mais explícita.

## Hierarquia visual

- Sidebar neutra: cinza claro ou grafite, marca discreta e navegação estável; o item ativo tem fundo e peso de texto, além do acento azul no ícone. A proposta verde/dourada foi rejeitada pelo usuário e substituída no estudo visual 02.
- Topo compacto: nome do lugar, escopo e acesso a andamento/avisos. Preferências de processamento e ação Sair ficam no menu/configurações; fechamento continua respeitando o comportamento real do desktop.
- Área central: miniaturas e resultado da intenção. Um título por área. Contadores de diagnóstico não aparecem antes da primeira ação de um catálogo vazio.
- Busca: uma linha principal; filtros ativos em chips, filtros avançados em painel. Agrupamento, grade/lista e densidade recuperam os padrões existentes.
- Inspetor contextual: preview, versões, organização e disponibilidade. Arquivo/caminho, SHA-256 e proveniência ficam em detalhes. Preview não recebe selo de cópia verificada por existir no cache.
- Área da tarefa: barra local com etapa atual e ação seguinte. Não deve exigir concluir a tarefa para usar Biblioteca ou sair do fluxo.
- Mensagem de erro: o que falhou, qual conjunto foi afetado, o que foi preservado e ação possível. Informação interna fica em detalhe copiável.

## Biblioteca e significado dos estados

A proposta é uma Biblioteca dos itens conhecidos, acessível depois da análise. `No acervo` é um estado/filtro, e não a condição para a foto existir na experiência. `Só nas fontes` informa que não há cópia registrada no acervo. `Indisponível agora` informa que os locais válidos conhecidos não estão acessíveis; cache pode permitir apenas uma prévia.

Essa decisão muda a consulta atual. `list_global_library` hoje restringe o resultado à preservação/cópia central e não deve ter seu contrato alterado silenciosamente. Criar uma consulta de leitura/modelo de apresentação para itens conhecidos; manter os contratos de cópia, evidência, busca e organização com testes correspondentes. A interface distingue explicitamente:

| Dimensão | Exemplos de estado | Consequência |
| --- | --- | --- |
| Identidade | Foto/vídeo; versões relacionadas; cópias exatas | Define como apresentar/selecionar, sem transformar similaridade em identidade binária |
| Disponibilidade | Fonte online; acervo online; somente preview; indisponível | Determina se pode abrir original, obter preview ou precisa conectar unidade |
| Escolha | Sugerido; escolhido para copiar; fora deste lote; pendente | Afeta o conjunto aprovado; não altera existência física do arquivo |
| Cópia | Não copiado; em andamento; verificado; precisa conferir | Exige evidência por destino e validade da observação |
| Proteção | Segunda cópia/serviço verificado; aguardando; desconhecido | Não é inferida de preview, pasta sincronizada ou backup do catálogo |

`Não incluir neste lote` não deve parecer exclusão física nem apagar uma escolha global anterior sem uma confirmação que explique isso. Onde o comando atual tem alcance global, a interface precisa nomear o alcance ou criar um conceito de lote separado. Não resolver essa diferença apenas trocando o texto de `exclude`.

## Storyboard 1 — primeiro uso e fonte simples

1. **Entrada:** `Sua biblioteca começa com uma pasta`. Ação principal `Adicionar fotos e vídeos`; alternativa `Restaurar um backup`. Dados locais criados ao iniciar, sem formulário de catálogo obrigatório. Instalação com biblioteca existente abre o conteúdo e oferece adicionar.
2. **Escolher pasta:** seletor nativo; nome sugerido pelo diretório; caminho completo sob detalhe. Mostrar recursividade/exclusões e explicar que nada será copiado nesse momento. Ação `Analisar pasta`.
3. **Durante análise:** manter fonte e itens que já puderem ser apresentados; total em descoberta identificado como parcial. Ação de pausa e acesso à Atividade; usuário pode navegar.
4. **Resultado:** miniaturas visíveis e resumo: `12 itens encontrados · 8 novos simples · 3 já conhecidos · 1 precisa de revisão`. São categorias de encaminhamento mutuamente exclusivas neste exemplo; versões e ocorrências têm contagens próprias. Identificar falhas/cobertura separadamente.
5. **Conferir:** novos simples aparecem sugeridos para o lote; conhecidos reaproveitam escolhas válidas; uma exceção fica pendente. Nada foi copiado ou decidido destrutivamente por essa sugestão.
6. **Próxima ação:** `Conferir cópia de 8 itens`; alternativa `Revisar 1 pendência`. Se não há destino, solicitá-lo dentro do resumo. Não obrigar resolver a exceção para copiar itens independentes.
7. **Confirmar:** origem/conjunto, versões incluídas, destinos, bytes novos, cópias existentes reaproveitadas e pendências. `Copiar 8 itens` aprova o snapshot concreto. Mudança relevante invalida aprovação.
8. **Conclusão:** `8 itens copiados e verificados`; mostrar falhas separadamente, `Ver na Biblioteca` e opção de proteção. A fonte permanece no mesmo contexto com histórico.

## Storyboard 2 — revisão de exceção

Entrada por uma pendência com motivo reconhecível: `Encontramos outra versão desta foto`. Mostrar lado a lado a escolha atual e a versão encontrada, com preview, dimensões, formato e diferenças relevantes. Arquivos de maior resolução não são presumidos melhores para todo uso; edição, RAW e vídeo exigem avaliação específica.

Ações: manter as duas no conjunto, ajustar o conjunto, deixar pendente e corrigir relação. A mudança na preservação anterior deve ter alcance e consequência explícitos. Escolher capa não decide descarte. Metadados têm proposta própria com doador, campos, proveniência e desfazer. Ao fechar, preservar fonte, consulta, seleção, posição e etapa de origem.

Propostas em lote mostram regra/motivo, exemplos, conjunto/revisão e exceções. Selecionar uma página não significa selecionar todos os resultados. Um lote por consulta exige IDs/snapshot no backend; não enviar um filtro mutável como aprovação permanente.

## Storyboard 3 — muitas fontes e decisões reaproveitadas

Fontes tem panorama pesquisável com nome, conexão, última análise completa/parcial, novos achados e próxima ação. Fontes sem pendências não dominam a lista. Filtros por online/offline, atualizadas, pendentes e falha são facetas da consulta.

Abrir uma fonte mantém contexto global: informa o que já existe em outras fontes e o que ainda não foi conferido. Não soma arquivos/bytes idênticos como cópias novas. Identidade de dispositivo e reutilização de cartão seguem o contrato do motor; um nome/caminho igual não é evidência suficiente.

Atualizar outra fonte reaproveita decisões válidas. Uma versão superior descoberta depois cria proposta comparativa com a escolha anterior e histórico, sem substituição automática. Nenhum resultado novo é incorporado silenciosamente em uma cópia já aprovada.

## Storyboard 4 — atividade e interrupção

Atividade reúne tarefas com ação `Abrir trabalho`, origem/destino, etapa, resultado, pendências e controles apropriados. O aviso de conclusão é um link para a tarefa ou para o resultado; não pede localizar manualmente uma aba.

Pausar confirma quando a operação realmente chega a estado pausado. Reabrir mostra `Trabalho interrompido — retomar quando quiser`; não retoma por recuperar a tela. Falhas agrupadas têm ação de tentar novamente nos itens afetados. Encerramento informa que o progresso está sendo guardado e tem política para erro de encerramento, sem deixar um diálogo eterno sem explicação.

## Storyboard 5 — proteção e recuperação

Página inicial responde: quais mídias têm cópias verificadas, onde e o que pede atenção. `Backup da organização` é uma área separada, com última execução e ação direta. Agendamento/retention em configurações desse backup. Restauração fica em ação dedicada com seleção, resumo, aprovação e instrução de reabertura.

Configuração Google não ocupa a rotina quando não usada. O fluxo atual de credencial desktop exige preparo técnico do usuário; simplificar só o layout não elimina esse custo. Uma integração com credencial distribuída pelo produto exigiria trabalho próprio e validação real; não prometer conexão com um clique na recuperação de UX.

Liberar espaço continua um trabalho separado com fonte, evidências, pendências, exportação e decisão manual. Nunca transformar o resumo de uma cópia em autorização implícita de remoção.

## Compatibilidade e reaproveitamento técnico

| Recuperar/reusar | Adaptar | Construir |
| --- | --- | --- |
| Tokens, tipografia, estrutura visual do shell, padrões de foco/modal | Extrair a estrutura de `LegacyApp` para componente comum sem carregar dados legados em toda tela | Roteamento/contexto comum e acesso explícito aos dois catálogos |
| Grade/lista/densidade/inspector/visualizador da galeria | `Gallery` está acoplada a `api`/`MediaAsset`; extrair apresentação ou introduzir adaptação de dados | Modelo de item com captura, versões, disponibilidade e evidências por cópia |
| Busca, chips e visões salvas | Estado por contexto com expiração/invalidação coerente | Consulta de itens conhecidos antes de copiar, com paginação/indexação |
| Comparador, metadados e decisões duráveis | Entrada/saída da revisão e alcance dos comandos | Resultado da análise com próximos passos e lote sugerido |
| Motor de cópia e aprovação versionada | Destino dentro do percurso da tarefa | Navegação de aviso/atividade para entidade específica |
| Backup/restauração/integridade | Agrupar por intenção e esconder configuração até ser necessária | Coordenação visual do estado da fonte e tarefa |

Não converter automaticamente o catálogo legado no global, não duplicar os itens existentes nem prometer busca unificada antes de implementar identidade/deduplicação de resultados entre modelos. Durante a transição, oferecer a biblioteca existente dentro da mesma estrutura, identificada claramente. O objetivo final é uma experiência comum; a compatibilidade pode exigir passos intermediários explícitos.

## Critérios executáveis de UX

Metas propostas para a nova experiência; ainda não medidas como resultados:

| Cenário | Critério de aceitação |
| --- | --- |
| Fonte simples | Sem digitar nome de catálogo; sem escolher réplica; selecionar pasta, conferir escopo e analisar; resultado com mídia e ação de continuação |
| Conteúdo antes de copiar | Mídia da fonte visível após a análise, com `Só na fonte`; original indisponível não é anunciado como acessível |
| Primeira viewport | Em 1400×900 e 760×520, grade/lista visível com itens quando há resultados; nenhuma página de filtros precede o conteúdo |
| Navegação | Biblioteca → fonte → comparação → retorno mantém consulta, posição e item; seleção não muda silenciosamente de alcance |
| Novo simples + exceção | Itens simples compõem proposta em lote; exceção pode ficar pendente; resumo aprovado lista exatamente o que será executado |
| Itens conhecidos | Reutilização de escolha/cópia válida explicada; nenhum trabalho físico redundante por padrão |
| Muitos arquivos/fontes | Cenário sintético com 20 fontes, 10 mil itens e paginação; observar localização da pendência e repetição de decisões, sem afirmar desempenho do acervo pessoal |
| Interrupção | Pausar, sair, reabrir, abrir tarefa e retomar explicitamente no mesmo conjunto |
| Sem espaço/offline | Motivo e ação visíveis junto à operação; contexto e decisões preservados |
| Alteração de revisão | Aprovação anterior invalidada quando necessário; UI explica a diferença antes de pedir nova aprovação |
| Acesso legado | Catálogo global existente não esconde a biblioteca anterior; acesso preserva organização e evita migração silenciosa |
| Encerramento | Conclusão responde o que terminou, o que não terminou e oferece ver o resultado |

Medir número de transições obrigatórias, repetição de decisões, tempo até a primeira mídia útil, perda de contexto e erros de interpretação do estado. Antes/depois usam a mesma tarefa e dados equivalentes. Não usar satisfação presumida nem substituir aceite do usuário por uma nota arbitrária de heurísticas.

## Escopo do protótipo

O estudo visual 02 abre na Biblioteca, com temas claro e escuro, fotografias de referência, tipografia Inter local e azul restrito a ações/seleção. Elimina a barra verde/dourada, as etiquetas preenchidas por foto e os resumos empilhados. Na fonte, seleção e próxima ação aparecem em uma faixa compacta; na Biblioteca, as fotos ficam livres de checkboxes.

Simula uma fonte com 12 itens: 8 novos simples, 3 conhecidos e 1 pendência; um deles é exibido como comparação de versões. Demonstra navegação estável, resultado na fonte, seleção do conjunto simples, revisão opcional, resumo/destino, execução e retorno à Biblioteca. Inclui alternância para o estado vazio e entradas de configuração de proteção. As fotografias são referências públicas do Unsplash, com URLs em `assets/sources.json`; nomes, datas e estados são fictícios. Não são mídias do usuário nem resultados de análise. O comparador repete uma imagem para representar o espaço reservado às versões; não demonstra diferenças de arquivo.

Controles do protótipo representam decisões de interação. Copiar, pausar, concluir, proteção e seleção não operam disco nem catálogo. Não usar seus números/estados como evidência de desempenho, integridade ou cobertura da aplicação. Favoritos/álbuns/visões avançadas e todos os estados de erro não estão implementados nessa demonstração.

Verificação do estudo 02: navegação e busca, densidade, foco ao fechar diálogos, seleção parcial de 7 fotos, pausa/retomada e segunda cópia de 1 foto sem perder as anteriores. Janelas de 1400×900, 760×520 e 390×844 sem overflow horizontal nos percursos verificados. Primeira foto da Biblioteca em y=286 px e y=235 px nas duas janelas desktop; na fonte, y=391 px e y=330 px. Onze estados auditados com axe, nos dois temas, sem violações detectadas nas regras WCAG A/AA selecionadas. Resultados em `evidence/proposta-check.json` e `evidence/proposta-accessibility.json`; isso não equivale a aceite de UX nem a uma auditoria completa de acessibilidade.
