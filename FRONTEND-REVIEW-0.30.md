# Revisão de frontend — 0.30.0-beta.1

Data de início: 04/10/2026
Baseline de produto: 0.29.1-beta.1, homologada pelo usuário para busca, Atividades e Duplicatas.
Direção: atualizar consistência, legibilidade e adaptação da interface sem trocar a linguagem visual ou os fluxos do Lumina.

## Direção visual

- Preservar Inter, superfícies quentes e neutras, verde/oliva, sidebar verde profunda e realce dourado já associados ao Lumina. Não introduzir uma nova fonte ou tema visual alheio.
- Manter o conteúdo fotográfico como foco; usar cor de destaque de forma contida, com ênfase visual para seleção e ações primárias.
- Usar tokens semânticos para texto/superfície, ação e seu texto, borda/foco, sucesso, aviso e erro. Um mesmo estado deve continuar legível nos dois temas.
- Conservar densidade útil para acervos grandes, mas evitar texto auxiliar diminuto, rótulos truncados sem acesso ao conteúdo e controles escondidos por rolagem/viewport.
- Padronizar controles acionáveis (altura, raio, borda, hover, pressionado, desabilitado e foco) sem uniformizar visualmente cards, miniaturas, mídia e controles de zoom.

## Achados confirmados no código

| Área | Achado | Ação 0.30 | Como validar |
| --- | --- | --- | --- |
| Cores e controles | Folhas legadas ainda fixam fundos brancos e verdes; texto pode ser herdado do tema ativo e ficar ilegível. Estados desabilitados também podiam clarear fundo e texto por opacidade aplicada ao controle inteiro. | Regras de formulário/ações ligadas a tokens; `--on-accent` por tema; cores semânticas para sucesso/aviso/erro e par dedicado para desabilitado. | Matriz automatizada de contraste em texto de botões e campos com conteúdo/placeholder, inclusive desabilitados, em todas as seções e duas paletas; inspeção visual normal/hover/foco/pressionado/desabilitado. |
| Descobrir | Nome de arquivo em miniatura rendia 3,87:1 em claro (texto `--muted` sobre superfície cinza clara). | Nome usa `--ink`; rótulo sobre fotografia continua com overlay escuro. | Checagem de contraste do smoke e inspeção de card com/sem thumbnail. |
| Tema do sistema | Claro/escuro/sistema e `matchMedia` já existiam, mas o teste anterior só verificava persistência e não a mudança ao vivo. | Marcar a seleção com `aria-pressed`; validar tema do Windows ao alternar `prefers-color-scheme`; declarar `color-scheme` cedo para controles nativos. | Playwright alterna OS claro/escuro com o app aberto e confirma que escolha manual permanece fixa. |
| Alto contraste | Não havia regra de teste `forced-colors`; paleta com valores de marca poderia sobrepor cores do usuário. | Usar cores do sistema em modo forçado; preservar substituição do navegador/Windows e contornos de foco. | Abrir todas as nove seções com `forced-colors: active`, conferir sem overflow e com inspeção manual no Windows. |
| Responsividade | O smoke anterior parava em 667 px e media queries mantinham sidebar fixa em janelas mais estreitas. Em 360 px, a comparação de processamento excedia a área útil e seis seções da navegação ficavam escondidas numa rolagem horizontal sem indicação. | Navegação compacta em grade 3×3 até 600 px, deixando as nove seções visíveis; reduzir grids, paddings e diálogos; empilhar rótulo e barra dos comparativos. | Matriz de seis larguras desktop (667, 760, 800, 1000, 1100, 1400 px) mais 430 px e 360 px, em claro/escuro; teste exige as nove opções na área visível, abre o inspetor e verifica sem scroll horizontal global. |
| CSS legado | Folhas `styles.css`, `gallery.css`, `discovery.css` e `activity.css` acumulam estilos e `!important`. | Corrigir os defeitos de forma centralizada e rastreável nesta versão, sem reescrever fluxos homologados. Migrar gradualmente as folhas em tarefas futuras, eliminando overrides redundantes conforme cada seção é revista. | Inspeção de cascata, TypeScript/build, testes funcionais e comparação de screenshots. |

## Boas práticas adotadas

- WCAG 2.2 AA: alvo mínimo 4,5:1 para texto comum; 3:1 para texto grande e contraste não textual relevante; foco de teclado claramente visível e não dependente só de cor. O teste automatizado verifica texto de botões/campos em superfícies sólidas. Texto sobre fotografia/gráficos e a conformidade integral ainda exigem inspeção visual, pois dependem da imagem/estado real.
- Usar `prefers-color-scheme` para modo Sistema e `color-scheme` para controles nativos/scrollbars, mantendo claro e escuro escolhidos pelo usuário.
- `forced-colors` não é tratado como dark mode: quando ativo, os pares devem vir das cores de sistema (`Canvas`, `CanvasText`, `ButtonFace`, `ButtonText`, `Highlight`, `HighlightText`) e não de hex fixo.
- Respeitar `prefers-reduced-motion`, uso por teclado, nomes acessíveis, escala/DPI e reflow sem perda de conteúdo.
- Referências consultadas em 04/10/2026:
  - W3C, WCAG 2.2 — contraste mínimo, contraste não textual e foco: https://www.w3.org/TR/WCAG22/
  - MDN, `prefers-color-scheme`: https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/At-rules/@media/prefers-color-scheme
  - MDN, `color-scheme` (inclui controles nativos e declaração antes do CSS para reduzir flash): https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/color-scheme
  - Microsoft Learn, temas de contraste do Windows e diferença para claro/escuro: https://learn.microsoft.com/en-us/windows/apps/design/accessibility/high-contrast-themes
  - Microsoft Learn, cor e contraste no Windows: https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/color

## Checklist funcional e visual de 0.30

1. Verificar Visão geral, Biblioteca (grade/lista/busca/filtros/inspector), Descobrir, Revisão, Fontes, Duplicatas, Álbuns, Atividade e Proteção.
2. Alternar manualmente claro, sistema e escuro; mudar a preferência do Windows com Sistema selecionado; reiniciar com cada preferência persistida.
3. Exercitar ações primárias/secundárias e campos vazios/preenchidos, selecionados, inválidos, desabilitados e com foco de teclado; confirmar texto legível.
4. Testar janela de 430×932 e 360×740, além de 667, 760, 800, 1000, 1100 e 1400 px, com escalas DPR diferentes. Nenhum controle deve ficar inacessível nem causar rolagem horizontal global.
5. Ativar tema de contraste do Windows (pelo menos High Contrast Black e High Contrast White) e checar controles, seleção, foco, badges, overlays e modais. O Playwright simula `forced-colors`; a validação real no dispositivo continua sendo gate de homologação.
6. Confirmar `prefers-reduced-motion` e navegação por teclado sem perda do foco.
7. Comparar anos; comparar mês equivalente em dois anos; rodar amostra e completo sob demanda; verificar cobertura, cartões equivalentes e diferenças neutras. Cancelar análise e conferir que não há operação em background órfã.
8. Regressão do baseline homologado: busca frontend/backend, Atividades, Duplicatas, setup/caminhos, importação/proteção, leitura somente de fontes, data de captura, tags, lugares e Explorer.

## Execução já feita

- O primeiro passe mediu 3,87:1 no texto dos botões de miniatura em Descobrir (tema claro); foi corrigido com token de texto principal.
- Navegação, busca, filtros, grade/lista e abertura do inspetor passaram em 430×932 e 360×740, claro e escuro; o smoke confirma que as nove seções cabem e são visíveis na grade. A menor janela desktop configurada (760×520), as seis larguras desktop e as duas estreitas passaram sem overflow global. O overflow do gráfico de desempenho em 360 px foi corrigido.
- O smoke completo mediu texto de botões/campos com conteúdo nas nove seções e no setup, acompanhou a troca do tema do sistema, percorreu as jornadas nos dois temas e passou no modo `forced-colors` simulado pelo Playwright.
- Comparação de anos e do mesmo mês em dois anos passou teste de UI em modo amostral e completo: executa duas análises sequenciais, compara taxas/totais com a fórmula B − A, mostra cobertura/modo e não atribui semântica positiva/negativa à diferença.
- `npm test`: 65 testes aprovados; `npm run build`: aprovado; `cargo fmt --check`: aprovado; `cargo test`: 150 aprovados e 2 ignorados (fixture RAW real e benchmark de escala); `cargo clippy --all-targets -- -D warnings`: aprovado; `npm audit --audit-level=moderate`: 0 vulnerabilidades. O teste visual real de alto contraste do Windows continua sendo gate manual do usuário.

## Portões para chamar a beta de pronta

- `npm run build`, testes Vitest e `npm run test:frontend` aprovados.
- `cargo fmt --check`, Clippy e toda suíte Rust aprovados, incluindo comparação de insights e cancelamento/cache se houver mudança backend.
- Smoke em todas as seções, claro/escuro, troca de tema do sistema, forced-colors e larguras estreitas sem erros de console nem overflow.
- Revisão visual dos screenshots em pelo menos 360, 800 e 1400 px e instalação/abertura do pacote Windows de teste.
- Homologação final do usuário ainda é necessária; teste sintético não substitui biblioteca real de 9.300 arquivos nem alto contraste efetivo do Windows.
