# Lumina 0.30.0-beta.1

Estado: pre-release beta publicada para homologação; validação técnica automatizada aprovada. Assinatura e aceite no dispositivo oficial continuam pendentes.
Base: branch `feat/0.30-insights-visual-review`, a partir da candidata homologada 0.29.1-beta.1.

## Entrega

- Comparação de insights sob demanda: dois anos ou o mesmo mês entre dois anos, amostral ou completa. Exibe total catalogado, proporções analisadas de proteção/revisão/GPS e equipamento predominante, cobertura e diferença neutra B − A.
- Análises comparativas são sequenciais para respeitar o cancelamento/cache já usados pelo comando de insights. Não há cálculo automático, job de fundo, migração de catálogo ou leitura/escrita dos originais novos para esta função.
- Review visual das nove áreas, correções sistêmicas de contraste/cores em controles, campos, pills e estados sem trocar a fonte Inter nem o modelo visual verde/oliva do produto.
- Claro, escuro e seguir Windows continuam selecionáveis; a escolha de sistema acompanha mudanças em tempo real. Campos nativos, foco, movimento reduzido e `forced-colors` tratados explicitamente.
- Navegação compacta 3×3 deixa as nove seções visíveis em viewport estreita; grids e comparativos refluem sem overflow. A janela Windows agora pode ser redimensionada a 760 × 520 DIP (antes 1000 × 700); 430 e 360 px permanecem ensaios browser de estresse, não tamanho mínimo oficial.
- Busca, Atividades e Duplicatas permanecem jornadas homologadas da 0.29.1 e são regressão obrigatória; setup, caminhos, importação/proteção e arquivos físicos não tiveram seu contrato alterado.

## Evidências e portões

Os achados e critérios estão em [FRONTEND-REVIEW-0.30.md](FRONTEND-REVIEW-0.30.md); escopo e histórico em [PRODUCT-STATUS-0.30.md](PRODUCT-STATUS-0.30.md); teste manual em [VALIDATION-0.30-BETA.md](VALIDATION-0.30-BETA.md).

A versão ainda não foi instalada/homologada no dispositivo oficial. O smoke Playwright usa dados sintéticos e não substitui o catálogo real. O tema de contraste real do Windows, o primeiro-run do instalador e o aceite no dispositivo oficial continuam sendo feitos pelo usuário.

Pacotes gerados em `artifacts/0.30/package/`: `Lumina_0.30.0-1_x64-setup.exe` e `Lumina_0.30.0-1_x64_en-US.msi`. Estão sem assinatura Authenticode; o Windows pode mostrar aviso de editor desconhecido. Os dois instaladores e o roteiro/evidências estão anexados à pre-release `v0.30.0-beta.1` no GitHub. Nenhum foi instalado aqui.
