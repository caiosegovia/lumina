# Registro de validação

Data: 07/11/2026, São Paulo. Referência principal: `929801f9e1ae7b0fe76a3ec43b40b6b7b5cf12b1` (`v0.30.0-beta.1`). Checkout: `review/ultima-publicada`.

## Ambiente e procedimento

Windows no workspace `C:\Users\caiog\Desktop\DEV\lumina`; Node 24.18.1, npm 11.16.0, Cargo 1.97.1. O README pede Node 22: não reproduzi o ambiente exato de Node da CI. Dependências instaladas com `npm ci`, preservando o lockfile. Binários e fixture LFS materializados pelo clone. A inspeção usa Edge headless com Playwright; horários de interação configurados em `America/Sao_Paulo`.

Foram lidos visão, escopo, arquitetura, status de produto/reviews de releases, testes, CI, configuração Tauri e os caminhos principais de frontend, inventário, cópia, proteção, migração, decisões, protocolos e processos. Não há `AGENTS.md` rastreado no checkout. Nenhum subagente foi usado.

## Resultados da 0.30

| Verificação | Resultado |
| --- | --- |
| `npm ci` | Concluído; nenhum lockfile alterado |
| `npm test` | **65 testes, 10 arquivos, aprovados** |
| `npm run build` | Aprovado: TypeScript + Vite; JS principal 352,87 kB / 105,00 kB gzip; CSS 131,11 kB / 25,20 kB gzip |
| `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check` | Aprovado |
| `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` | Aprovado; [log](evidence/clippy.txt) |
| `cargo test --manifest-path src-tauri/Cargo.toml -- --test-threads=1` | **150 aprovados, 2 ignorados, 0 falhas**; [log](evidence/rust-tests.txt) |
| `npm run test:frontend` | Aprovado: oito larguras, claro/escuro, busca e geometria; forced-colors simulado aprovado |
| `npm run test:browser` | Aprovado: foto/vídeo, zoom, fullscreen, controles e reprodução em 1400×900, 1100×700 e 1000×700 |
| `npm audit` | **Reprovado no gate de segurança:** 5 pacotes com alertas, 3 altos e 2 moderados |
| `npm audit --omit=dev` | Zero vulnerabilidades reportadas |
| Axe nas nove telas, claro/escuro | Contraste apontado nas nove telas claras e em Proteção escura; demais telas escuras sem violações detectadas naquele estado |
| Inspeção independente de geometria | Biblioteca sem overflow global em 1000×700, 760×520 e 360×740 |
| Modal de importação | Reproduzidos: Escape não fecha, foco alcança fundo, papel dialog ausente |
| Falha inicial do dashboard | Reproduzida por API sintética: spinner sem erro/retry |
| Data manual, perto da meia-noite | Capturado argumento IPC demonstrativo em UTC; documentada a necessidade de contrato de calendário/fuso |

Dois testes Rust ignorados: fixture RAW local (`LUMINA_REAL_RAW_FIXTURE`) e benchmark específico de 100 mil/500 mil com concorrência. A suíte contém outros testes de catálogo grande; isso não substitui os cenários ignorados nem um ensaio com 1 TB.

## Evidências

- [Varredura de telas e axe](evidence/browser-review.json): nove telas em dois temas, métricas e seletores de contraste, foco do modal. O campo de erros do navegador ficou vazio na amostra.
- [Interações adicionais](evidence/targeted-interactions.json): correção de data e falha inicial do dashboard.
- [Resumo de dependências](evidence/npm-audit-summary.json): pacotes, severidades e advisories consultados pelo npm na data.
- Screenshots `00`–`14` em `evidence/`; a suite do repositório também gerou artefatos em `artifacts/0.30/frontend` e `artifacts/0.28` (paths históricos definidos nos scripts).

O harness independente concluiu as 18 varreduras e os checks de geometria/modal, mas sua primeira sequência de correção de data encerrou por timeout: a ação havia migrado para “Mais ações” na 0.30. O fluxo foi ajustado apenas no script temporário de inspeção e executado separadamente com sucesso. Esse timeout não foi classificado como falha do produto. As suítes oficiais acima concluíram com exit code 0, exceto a auditoria de dependências.

## Escopo da execução

Não instalei um MSI/NSIS, não abri o perfil pessoal do Lumina, não conectei Google, não li o acervo real, não executei limpeza/migração em dados pessoais e não publiquei alterações. As suítes existentes podem criar/copiar/remover seus próprios fixtures temporários.

O modo navegador demonstra componentes e contratos simplificados. Seus números de favoritos, fontes, proteção e thumbnails não são plenamente consistentes; isso foi tratado como limitação do mock. As alegações de integridade backend baseiam-se em leitura e testes Rust; os achados estáticos R01–R03 exigem reprodução isolada antes da correção.

## Comparação com a branch padrão

A primeira inspeção foi da main 0.24.2, antes de conferir a lista completa de pré-lançamentos. Nela passaram 44 testes frontend, build, formatação e 138 testes Rust, com dois ignorados. O dev server antigo caiu com `EBUSY` ao observar `src-tauri/target` durante build Rust; a configuração 0.30 já ignora esse diretório. Também já estão corrigidos na 0.30 o plano que ignorava manter/revisar e o overflow antigo do inspetor/toolbar. Essas observações estão preservadas em `evidence-main-0.24/`, sem compor o backlog de defeitos atuais.

## Pendências para homologação futura

1. Windows/WebView2 instalado, alto contraste real, escala e interação manual.
2. Dataset representativo de câmeras, drone, Meta/celular, RAW, HEIC, codec de vídeo e sidecars.
3. Falhas de I/O, espaço, desconexão e kill entre etapas, em bibliotecas descartáveis.
4. Retomada e teste de restauração; validação de schemas e snapshots no upgrade.
5. Memória da árvore inteira, tempo por etapa e endurance de duas horas com volume representativo.
6. Aceite de Caio sobre a jornada e a evidência exibida. Build verde não fecha essas pendências.
