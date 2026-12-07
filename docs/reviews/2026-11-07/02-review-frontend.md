# Review do frontend

Base: 0.30.0-beta.1. Inspeção de código React/TypeScript/CSS, screenshots das nove áreas em claro e escuro, navegação e verificações no Edge headless. As imagens usam dados demonstrativos: thumbnails vazias e números incoerentes do mock não provam defeito no catálogo desktop.

## 1. Parecer visual e de experiência

A identidade verde/oliva, tipografia Inter, navegação persistente e componentes de biblioteca formam uma base consistente. A 0.30 melhorou a busca, separou o visualizador e corrigiu problemas importantes de reflow. Não há motivo para trocar a identidade visual.

O principal problema de experiência é a falta de uma narrativa operacional contínua. Há nove entradas de navegação e múltiplas maneiras de entrar em importação, revisão, duplicatas e proteção, mas a pessoa ainda precisa deduzir em qual etapa seu acervo está. Para o caso de Caio, a primeira tela deve responder “quais fontes já conhecemos e o que falta mapear?”, antes de apresentar composição, crescimento e desempenho.

## 2. Avaliação por área

| Área | O que funciona | Problema ou oportunidade | Proposta concreta |
| --- | --- | --- | --- |
| Setup | Escolha de pastas, mensagens de reparo e validação antes de continuar | Exige dois destinos antes de conhecer o acervo; mistura criação e recuperação | Iniciar por um catálogo local; oferecer mapear fontes; configurar destino na fase de copiar; proteção opcional e explícita |
| Visão geral | Cards, contexto temporal e frescor do snapshot | Gráficos e detalhes técnicos dominam; não orienta a jornada; erro inicial vira spinner | Resumo de fontes, cobertura do inventário, espaço e próximas decisões; gráficos em área secundária; erro recuperável |
| Biblioteca | Busca explícita, filtros, grade/lista, cursor, seleção e painel de inspeção | Muitos chips antes do conteúdo; badges podem encostar na identidade do arquivo; seleção e ações extras exigem aprendizado | Barra principal curta; opções avançadas progressivas; legenda de estados e área reservada aos badges; retorno consistente após ações |
| Visualizador | Foto/vídeo, fit/1:1/fill, zoom, fullscreen e limites de pan | Modo demo não carrega mídia real; é necessário homologar RAW/vídeos dos dispositivos e erro de codec | Manter componente separado; mostrar carregamento/erro/proveniência; navegação por teclado com foco previsível |
| Descobrir | Memórias, períodos, bursts e comparação; processamento sob demanda | “Bursts”, manutenção e índices são conceitos técnicos; sugestão não explica sempre a decisão | Usar “sequências”; explicar critérios da melhor candidata; distinguir sugestão de decisão; priorizar depois do mapa de fontes |
| Revisão | Contadores e lista de falhas por arquivo com orientação | Pendências de natureza diferente têm peso visual semelhante; várias ações de manutenção antes da fila | Ordenar por risco/ação pendente, agrupar técnico em manutenção; levar ao conjunto exato; não somar categorias sobrepostas como arquivos únicos |
| Fontes | Lista persistente, conectado/offline e última análise | “Adicionar fonte” abre a jornada de importação; não há visão transversal de cobertura, bytes únicos e comparação | Tornar Fontes a entrada inicial; cadastrar/analisar sem copiar; distinguir total observado, confirmado por hash e estimado |
| Duplicatas | Grupo compacto, expansão, decisão e gate de proteção; plano atual respeita manter/revisar | “Protegidas” e “Elegíveis” usam o mesmo critério no filtro; decisão e cópia central parecem próximas de limpeza | Separar igualdade de conteúdo, decisão editorial e elegibilidade; “Ver cópias idênticas”; deixar plano de remoção em etapa posterior |
| Álbuns/Tags/Pessoas | Organização virtual e contagens | Três conceitos distintos sob uma tela; instrução de pessoas não corresponde a ação na galeria | Manter álbuns e tags; restaurar associação manual ou ocultar instrução; explicar que álbum não cria cópia |
| Atividade | Fila/execução/atenção/histórico, atualização manual e heartbeat contextual | Histórico técnico ainda é o modelo que une a jornada; toast global chama qualquer conclusão de importação | Resumo por tipo: análise, cópia, réplica, verificação; causa, resultado e uma próxima ação por item |
| Proteção | Saúde, pendências e cópia verificável; nuvem com estado desconhecido | Mistura backup, cache e migração; “Nuvem Google” sugere uma integração não existente | Separar proteção de manutenção/armazenamento; nuvem só aparece se configurada; permitir modo de um disco com risco descrito objetivamente |

Evidências principais: [dashboard](evidence/01-light-Visao-geral.png), [biblioteca](evidence/02-light-Biblioteca.png), [inspetor](evidence/10-inspector.png), [duplicatas](evidence/06-light-Duplicatas.png), [proteção](evidence/09-light-Protecao.png).

## 3. Acessibilidade e legibilidade

### Contraste

A varredura axe com regras WCAG 2 A/AA e 2.1 AA encontrou `color-contrast` nas nove telas claras. Exemplos: `--muted` resultou em aproximadamente **4,27:1** sobre o canvas, abaixo do limiar de 4,5:1 reportado pela ferramenta para aquele texto. A Biblioteca apresentou 20 nós apontados no estado amostrado; são ocorrências naquela tela, não 20 defeitos independentes.

No tema escuro, oito das nove telas amostradas não tiveram violações detectadas; Proteção apresentou dois nós de contraste. Isso não certifica conformidade integral: axe não verifica todas as combinações de conteúdo, fotos, foco e interação.

O smoke do projeto passou porque mede principalmente texto de botões e campos sobre superfícies sólidas, com exclusões específicas. A inspeção adicional alcança também textos informativos. Portanto os resultados não são contraditórios.

**Ação:** corrigir tokens de texto secundário, estados e badges na origem; conferir claro/escuro/alto contraste. Evitar uma nova camada de seletores para compensar cada card individualmente. Validar também ícones, foco, seleção e texto sobre mídia.

### Modais, menus e teclado

No diálogo Nova importação:

- `Escape` deixou o modal aberto;
- a consulta por papel `dialog` encontrou zero;
- Tab passou pelos botões da navegação atrás do overlay;
- não houve transferência de foco para o conteúdo do modal.

A implementação de comparação e de visões salvas já declara semântica melhor, mas não é uma solução compartilhada. Apenas acrescentar `aria-modal` não resolve o foco. O [padrão de diálogo modal da W3C](https://www.w3.org/WAI/ARIA/apg/patterns/dialog-modal/) orienta foco inicial, contenção da sequência de Tab, fechamento por Escape e retorno do foco ao acionador.

**Ação:** componente de diálogo único, fundo inerte, título associado, foco restaurado, Escape com regra explícita para formulário alterado. Padronizar menus com teclado e estado expandido; rótulo em todo botão só com ícone. Usar status/alertas para sucesso e falha, sem depender de toast transitório.

### Tipografia e densidade

Inter embarcada reduz dependência de fonte externa. Contudo textos auxiliares ainda chegam a 9–11 px em cards, pills e estilos legados. Na revisão visual, isso dificulta ler motivo, origem e evidência, justamente os dados necessários para confiar na operação.

Proposta de escala para validação, não alteração já feita: 14–16 px para conteúdo e controles principais, pelo menos 12–13 px para informações auxiliares relevantes; títulos com hierarquia curta. A decisão final deve considerar 100%, 125%, 150% e 200% no Windows e a janela mínima real.

## 4. Responsividade

A matriz do projeto passou em **1400, 1100, 1000, 800, 760, 667, 430 e 360 px**, em claro e escuro, incluindo DPRs diferentes e alto contraste simulado. A inspeção independente da Biblioteca também mediu `scrollWidth === innerWidth` em 1000, 760 e 360 px. O inspetor da 0.30 usa a largura real do canvas e não apresentou a sobreposição antiga vista na main.

Não recomendo reabrir a responsividade como uma reescrita geral. Recomendo preservar esses checks e adicionar os estados que faltam: texto longo de fonte, caminhos UNC, nomes extensos, erro/retry, diálogo com teclado e fila cheia. DPR não substitui integralmente a escala de texto e o alto contraste reais do Windows.

## 5. Estado e fluxo de dados

| Situação | Comportamento observado/lido | Mudança proposta |
| --- | --- | --- |
| Startup sem resposta válida | `Promise.all` sem recuperação visual local | Estado de erro recuperável; separar catálogo offline de app indisponível |
| Dashboard sem snapshot e com erro | Spinner sem mensagem ou retry; reproduzido | Mostrar falha inicial e próxima ação |
| Saúde no topo | Mensagem fixa | Estado derivado da mesma consulta e data da evidência |
| Fechar análise | Espera assíncrona sem cancelamento da UI | Desligar observador; manter job no manager |
| Histórico de múltiplos tipos | Toast associa conclusão à importação | Mensagens pelo tipo e resultado real |
| Aplicação de múltiplas tags | Operações independentes | Transação de ação única ou apresentação explícita da parcialidade |
| Cache da galeria | LRU de thumbnails, mas páginas acumuladas | Janela de dados com posição e cursores recuperáveis |
| Preferências/sessão | `localStorage`, estado de módulo e hooks | Validar enums persistidos e ter reset/migração de preferências |
| API demonstrativa | Parte dos filtros e números é simplificada | Dataset determinístico e contrato representativo para QA, sem confundir demo com desktop |

## 6. Organização do frontend

`App.tsx` tem aproximadamente 1.770 linhas e `Gallery.tsx` 1.220. A quantidade não é defeito por si só, mas os arquivos reúnem mudanças com riscos e motivos diferentes. Sugiro extrair por jornada conforme ela for alterada, preservando os componentes já separados.

Estrutura conceitual futura: shell e navegação; fontes/inventário; revisão e plano; biblioteca/visualizador; atividades; proteção; componentes comuns de diálogo, feedback e formulários. Uma camada de domínio deve traduzir estados de jobs em capacidade, motivo e próxima ação; páginas não devem inventar esses rótulos isoladamente.

Reaproveitar a API existente, com contratos tipados e erros categorizados. Uma store/hook compartilhada para observar jobs e invalidar dados resolve a duplicação antes de considerar uma nova biblioteca de estado. A escolha de dependências fica para uma decisão de implementação aprovada.

## 7. Ordem do trabalho visual

1. Saúde, erros e resultados confiáveis.
2. Diálogos, foco e feedback.
3. Vocabulário e progressão do usuário.
4. Fontes como mapa e plano de consolidação.
5. Revisão de duplicatas/versões com motivo e consequência.
6. Contraste, tamanhos e tokens sem regressão responsiva.
7. Refinamentos de composição e descoberta, depois dos gates de integridade.

Uma revisão estética isolada melhoraria a aparência, mas não resolveria o “way of work” descrito por Caio. O desenho proposto em [05-wireframe.svg](05-wireframe.svg) prioriza a decisão seguinte e a cobertura do inventário.
