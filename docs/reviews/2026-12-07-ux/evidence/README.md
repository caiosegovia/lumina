# Evidências da revisão

Capturadas em 07/12/2026 no executável do pacote `0.30.0-beta.2`, em WebView2, com viewport solicitada de 1400×900. Perfil novo em `artifacts/ux-review-2026-12-07/isolated-profile`; apenas `original.png` e `reduced.png` sintéticos, sem mídias pessoais. Não houve cópia/limpeza/restauração/Google.

| Captura | Estado |
| --- | --- |
| `01-entry.png` | Entrada de primeira execução, com duas opções de fluxo |
| `02-create-catalog.png` | Nova entrada pede criar catálogo |
| `03-empty-catalog.png` | Catálogo criado sem fontes, Biblioteca vazia com controles completos |
| `04-registered-not-scanned.png` | Pasta cadastrada; análise ainda exige comando separado |
| `05-scanned-library-empty.png` | Dois arquivos identificados; Biblioteca continua vazia |
| `06-review.png` | Primeira miniatura em y≈890; restante do topo ocupado por administração/modos |
| `07-no-destination.png` | Plano sem destino cadastrado |
| `08-protection.png` | Proteção com várias intenções, altura total 3860 px |
| `baseline-library-demo.png` | Captura histórica de 07/11, dados demonstrativos do shell/galeria anterior; não foi refeita nesta rodada |

`observations.json` registra os estados, altura do documento e posição das primeiras linhas. Caminhos do workspace foram substituídos por `[workspace]` no JSON. Nas capturas, caminhos são apenas das pastas sintéticas de QA.

Verificações reproduzidas: buscar `original` → abrir revisão → voltar à Biblioteca resulta em campo vazio. Reabrir com catálogo global existente não oferece a navegação anterior nem botão Voltar. Lista de headings/botões do JSON é instrumentação auxiliar do DOM e pode conter descendentes de `details` fechados; não deve ser usada como contagem de controles simultaneamente visíveis.

Para reproduzir, usar perfil novo via `LUMINA_DATA_DIR`/`WEBVIEW2_USER_DATA_FOLDER`, iniciar a beta.2, seguir os estados acima, sem registrar fontes pessoais. O script de captura desta rodada permanece em `artifacts/ux-review-2026-12-07/walkthrough.mjs`; ele usa fixtures locais de QA e não é uma suíte de CI.

## Proposta demonstrável

`proposta-fonte-1400.png`, `proposta-biblioteca-1400.png` e `proposta-fonte-760.png` mostram o HTML de proposta, sem backend. A checagem `proposta-check.json` cobre dez comportamentos da simulação: itens antes da cópia, lote simples sugerido, retorno do foco, busca preservada, aprovação, pausa/retomada, contagens após cópia/subconjunto, entrada vazia e ausência de overflow em 760 px.

Primeiro card na proposta: y≈453 em 1400×900 e y≈294 em 760×520. A comparação com y≈890 da aplicação atual ilustra a ocupação do topo; não é um teste A/B com o mesmo dataset, uma medição de desempenho ou aceite do usuário. Não houve nova execução da suíte de aplicação nesta revisão documental/de protótipo.

`proposta-accessibility.json`: nenhuma violação detectada na auditoria axe WCAG A/AA/2.1 AA do estado de fonte em 760×520. Foram corrigidos contrastes do texto secundário durante a preparação. Esse resultado cobre apenas o estado auditado e não declara conformidade completa nem aprovação de UX.
