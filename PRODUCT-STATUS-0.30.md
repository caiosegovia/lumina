# Reconciliação de produto — preparação da 0.30

Data da revisão: 04/10/2026. Base observada: branch `feat/0.29-gallery-search`, tag publicada `v0.29.1-beta.1`, PR #3 aberto contra `main`. Homologação do usuário registrada em 04/10/2026.

Este documento reconcilia promessas antigas com os artefatos e relatos disponíveis. “Implementado” significa que há código/registro de release; não significa que Caio aceitou a jornada atual no dispositivo oficial. Itens antigos sem evidência suficiente ficam como “revalidar”, em vez de serem chamados de entrega ou defeito confirmado.

## Situação da candidata atual

| Jornada | Evidência | Estado |
| --- | --- | --- |
| Busca frontend e backend | Busca e tela aprovadas pelo usuário; CI, matriz responsiva e smoke no executável também passaram | **Homologado pelo usuário** |
| Atividades: Aguardando, execução, atualização manual e heartbeat | Teste do usuário pareceu bom; testes automatizados e CI aprovados | **Homologado pelo usuário** |
| Revisão de duplicatas: expansão, pills e decisões | Teste do usuário pareceu bom; proteção das decisões coberta por testes Rust e smoke | **Homologado pelo usuário** |
| Importação, deduplicação exata e réplica verificada | Smoke do executável isolado; cópias originais do fixture preservadas | Regressão técnica aprovada; homologação funcional geral indicada, catálogo grande não detalhado neste feedback |
| Foto/vídeo, zoom, tela cheia e saída | Smoke do executável e suíte de visualizador | Regressão automatizada aprovada; feedback atual não registra aceite individual desta jornada |
| Fonte, caminhos, tags, favoritos e álbuns existentes | Não há migração no 0.29.1; roteiros anteriores cobrem regressão | Revalidar após atualização no perfil de homologação |

Validação: 64 testes frontend aprovados; 150 testes Rust aprovados e 2 ignorados; formatação, Clippy, build, auditoria, CI e instaladores aprovados. O usuário aprovou a correção da busca frontend/backend e considerou boas as jornadas de Atividades e Duplicatas. O desktop smoke usa cinco arquivos sintéticos; não confundir essa evidência automatizada com o tamanho do catálogo pessoal.

## Estado técnico da 0.30 em desenvolvimento

Branch `feat/0.30-insights-visual-review`, commitada e publicada como pre-release `v0.30.0-beta.1` no GitHub. A matriz frontend atual, os testes comparativos de insights, build, formatação, Clippy, auditoria (`0` vulnerabilidades) e 150 testes Rust passam; dois testes Rust seguem ignorados por dependerem de fixture RAW local/benchmark específico. Os instaladores NSIS e MSI 0.30.0-1 foram gerados no workspace e anexados à release, mas estão sem assinatura Authenticode. Nenhuma instalação real foi feita: revisar o Windows de alto contraste e homologar no dispositivo/catálogo oficial continuam pendentes.

## Acordos anteriores: status que precisa permanecer visível

| Acordo ou necessidade | O que os registros posteriores mostram | Próxima classificação |
| --- | --- | --- |
| Insights por amostra e sob demanda para acervo/ano/mês | Painel oferece amostra/completo; pedido Rust atual aceita ano, mês e modo | Implementado; confirmar uso/clareza. Não confundir com comparação entre períodos |
| Comparar períodos e obter insights por lugar/equipamento/tag | `InsightRequest` não aceita dimensão nem dois períodos; este escopo não consta como entregue em 0.26–0.29.1 | Gap funcional confirmado no contrato atual; definir casos de uso antes de desenhar a solução |
| Duplicatas compactas com pills, expansão e decisão segura | Interface expande grupos sob demanda; Rust protege candidatos por réplica verificada; modelo tem decisão/segurança | Implementado; homologar entendimento de cópias, ocorrência e decisão no uso real |
| Confiança editorial para grupos de duplicatas | Modelo atual classifica segurança e decisão, não possui campo de confiança do grupo | Gap técnico confirmado; decidir se confiança é necessária para duplicatas exatas por hash |
| Explicar falhas técnicas por arquivo/etapa e oferecer retry aplicável | Tela atual mostra nome, caminho, motivo por etapa, data, orientação, filtro, paginação e retry de preview quando aplicável | Implementado e com testes frontend; reteste oficial, não contar como feature nova da 0.30 |
| Jobs idempotentes, estado/causa próximos do trabalho e retomada clara | Existem filas persistentes, lease/heartbeat, etapas, cancelamento e retomada; tela separa fila/atividade e evita chamar falta de atualização de travamento | Infraestrutura e apresentação existem; comportamento com jobs do catálogo real continua sob dúvida e precisa de evidência antes de fechar |
| Telemetria comparável ao longo do tempo e entre dispositivos | Diagnósticos locais existem; promessa longitudinal/multidispositivo permanece no antigo plano 0.23/1.0 | Não comprovada; reduzir para diagnóstico exportável e comparável se ainda necessário |
| Agendamento por janela de uso/política de bateria | Consta no plano 0.23; não aparece nas releases recentes | Backlog não reconfirmado; fora do pacote até demonstrar necessidade atual |
| Mapa privado opcional e geodados regionais atualizáveis | Consta no plano 0.23; versões posteriores focaram geocodificação offline/nome proveniente | Backlog não reconfirmado; fora do pacote até demonstrar necessidade atual |
| Revisão visual de fonte, legibilidade, tags e Descobrir | 0.28 registra Inter, temas, contraste, criação/aplicação de tags e simplificação de Descobrir | Implementado segundo release; aceite visual histórico foi melhor, mas testar busca/layout da 0.29.1 separadamente |
| Fonte, originais, datas de captura e privacidade | Invariantes repetidos em releases; smoke 0.29.1 não alterou a fonte sintética | Regressão de release coberta; preservar como gate obrigatório |

## Escopo aprovado em desenvolvimento — 0.30

1. **Comparação de insights sob demanda:** comparar dois anos ou o mesmo mês em anos diferentes, em modo amostral ou completo. Apresentar cobertura e diferença numérica sem rotular aumento como "melhoria"; incluir composição, proteção, revisão, geolocalização e equipamento quando disponíveis. Não iniciar análise automaticamente nem tocar nos originais.
2. **Revisão integral do frontend:** avaliar as nove seções, componentes, cores, tipografia, espaçamento, hierarquia, estados de interação, legibilidade, foco por teclado, formulários, painéis e modais. Preservar a identidade verde/oliva, a família Inter e o modelo funcional do Lumina; corrigir causas sistêmicas de estilos branco-sobre-branco.
3. **Temas resilientes:** claro, escuro e seguir o sistema; reação em tempo real a mudanças do tema do Windows; controles nativos coerentes; respeitar `forced-colors`/alto contraste e movimento reduzido.
4. **Responsividade de ponta a ponta:** testar todas as seções e jornadas em janelas desktop, DPI/escala elevada e larguras estreitas; corrigir overflow, conteúdo comprimido, controles inalcançáveis e diálogos que excedem a área útil.
5. **Preservar as jornadas aceitas em 0.29.1:** busca, Atividades e Duplicatas são baseline homologada; setup, paths, importação/proteção, fontes somente leitura, datas, Explorer, preview, tags e lugares são gates de regressão, não retrabalho planejado.

O comparativo de Insights será limitado ao contrato atual de catálogo e aos indicadores que a análise já calcula. Filtros por lugar/equipamento/tag, mapa, bateria, telemetria entre dispositivos, reconhecimento facial e verificador independente ficam fora desta versão até especificação e priorização explícitas.

## Achados iniciais do review frontend 0.30

- A base Inter, a paleta e a preferência de tema já existem, mas os CSS legados ainda definem botões/campos com superfícies brancas fixas; no tema escuro, texto herdado claro pode acabar branco sobre branco.
- Cores de ação `var(--green)` com texto branco não são portáveis ao tema escuro, onde o verde de marca é claro. Precisam de par semântico `--on-accent`.
- O smoke anterior cobre 667–1400 px e screenshots, mas não mede contraste, não simula troca do tema do sistema em runtime, não verifica `forced-colors` nem tamanhos menores.
- A primeira medição funcional encontrou contraste 3,87:1 em nomes de arquivos nos botões de miniatura da seção Descobrir; a regra foi corrigida para usar o token de texto principal e passa pelo novo teste.
- Há estilos concentrados em folhas CSS históricas e vários `!important`. O pacote adota uma camada final de correção rastreável; a consolidação/migração progressiva das folhas segue sem uma reescrita que arrisque as jornadas homologadas.

Evidência detalhada, decisões visuais e matriz de validação: [FRONTEND-REVIEW-0.30.md](FRONTEND-REVIEW-0.30.md).

Mapa offline, agendamento por bateria e telemetria entre dispositivos ficam em “não priorizado” até reconfirmação. Reconhecimento facial e verificador independente permanecem explicitamente fora do escopo.

## Processo para acelerar sem perder acordos

- Manter esta tabela como fonte única; toda solicitação recebe identificador, critério de aceite e status: planejada, em desenvolvimento, implementada, automatizada, pronta para homologação, aceita ou adiada/retirada.
- Fechar o pacote 0.30 com as jornadas prioritárias e limites de escopo antes de implementar. Só defeito bloqueador de homologação entra fora do combinado.
- Cada entrega deve ligar requisito → teste automatizado → teste no executável → resultado do usuário. “Publicada” e “aceita” são estados diferentes.
- Usar um PR por release, atualizado contra a baseline, em vez de acumular várias versões em uma branch/PR. A branch atual contém 12 commits e 79 arquivos acima da `main` 0.24.2; a integração precisa acontecer após aceite explícito desta beta.
- Ao final de cada homologação, registrar aprovado/reprovado por jornada. O próximo pacote começa pelas reprovações e itens priorizados, não por uma promessa genérica de “completo”.

## Decisões ainda abertas

Esta auditoria confirma alguns gaps pelos contratos/código e encontra implementações que estavam descritas como pendentes em notas antigas. A homologação do usuário fecha a busca, Atividades e Duplicatas da 0.29.1. Itens antigos sem pedido recente não entram automaticamente na 0.30.
