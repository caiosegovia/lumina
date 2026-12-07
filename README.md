# Lumina

**07/12/2026 — revisão de UX em andamento.** A experiência da beta.2 foi rejeitada pelo usuário; a homologação pessoal está suspensa. [Diagnóstico comparativo, regressões e proposta de recuperação](docs/reviews/2026-12-07-ux/README.md). Os resultados técnicos anteriores não constituem aceite de experiência.

Roteiro de homologação: [testes da beta.2, com passos e resultados esperados](docs/ROTEIRO-TESTES-0.30-BETA.2.md), preparado em 07/12/2026 para o commit `6d6333c`.

Estado local: [catálogo global, revisão, acervo, Biblioteca, proteção e continuidades, incluindo o pacote de 04/12/2026](docs/research/2026-11-22-capturas-acervo.md). O [plano consolidado](docs/research/2026-11-19-plano-consolidado.md) define o escopo. A Biblioteca oferece exploração local por lugar e período, coleções geográficas e tags/álbuns específicos por versão, com herança da captura e desfazer. O comparador apresenta sugestões de bursts com frações de segundo, confirmação manual e dispensa persistente. A comparação apresenta indícios de recorte/tratamento de fotos e amostragem temporal de imagem/áudio de vídeos. O catálogo tem backup periódico opcional, retenção de versões automáticas e envio retomável de pacotes ao Drive. A integração com uma conta Google real, a escala do acervo e o aceite final da experiência continuam pendentes.

Entrega anterior de 07/11/2026: [fases 0 e 1 — o que mudou, validação e como conferir](docs/PHASE-0-1-DELIVERY.md). Contrato: [escopo e estados](docs/PHASE-0-1-CONTRACT.md).

Versão de testes local: **0.30.0-beta.2** — [novidades e limites](RELEASE-0.30-BETA.2.md), [roteiro de testes e recuperação](VALIDATION-0.30-BETA.2.md). Escopo/estado: [produto 0.30](PRODUCT-STATUS-0.30.md); review visual e roteiro: [frontend 0.30](FRONTEND-REVIEW-0.30.md); [entregas históricas da 0.29.1](RELEASE-0.29.1-BETA.md) e [aceite homologado](VALIDATION-0.29.1-BETA.md). A [arquitetura da busca](ARCHITECTURE-0.29.md) permanece vigente.

Pacote privado de testes: [ZIP para Windows x64](artifacts/releases/Lumina-0.30.0-beta.2-windows-x64.zip). Extraia tudo e abra `Iniciar-teste.cmd` para usar um perfil separado. A entrega reúne 520 testes aprovados, validação dos instaladores e uma amostra de 40 mídias reais; o aceite pessoal permanece pendente.

Fontes vigentes: [escopo preservado](SCOPE-0.22.2.md), [contrato não funcional](NFR-0.22.2-RESILIENCE.md), [arquitetura-alvo](ARCHITECTURE-0.22.2.md), [auditoria arquitetural](ARCHITECTURE-AUDIT-0.22.2.md), [plano de remediação](REMEDIATION-0.22.2.md) e [matriz de rastreabilidade](TRACEABILITY-0.22.2.md).

A anatomia, os wireframes responsivos e os estados da nova galeria estão registrados em [DESIGN-0.15-GALLERY.md](DESIGN-0.15-GALLERY.md).

Lumina é um aplicativo desktop local para inventariar, consolidar, deduplicar e proteger grandes acervos de fotos e vídeos espalhados por discos, cartões e pastas.

> Projeto em desenvolvimento ativo. Antes de usar com um acervo importante, mantenha cópias independentes e valide o fluxo com uma amostra.

## Princípios

- As fontes são somente leitura: o Lumina não move, edita nem exclui os arquivos originais.
- A cópia é promovida ao acervo somente depois da verificação SHA-256.
- Conteúdo idêntico ocupa um único arquivo no acervo, preservando as ocorrências de origem.
- Catálogo, cache, relatórios e temporários ficam separados dos originais.
- “Protegido” confirma a réplica local; não afirma que o Google Drive terminou o upload remoto.

## Funcionalidades atuais

- Análise recursiva, fontes persistentes/offline e exclusão de diretórios de sistema.
- Deduplicação exata, hash seletivo e hash integrado à cópia.
- Inventário amplo de fotos, vídeos e RAW com ExifTool em lotes, FFmpeg e FFprobe empacotados.
- Importação retomável, controles de trabalhos e relatórios técnicos.
- Galeria em grade ou lista, paginação por cursor, filtros rápidos, pills, preview HD progressivo e metadados EXIF sob demanda.
- Seleção contextual, comparação de até quatro mídias, tags pesquisáveis/criáveis, undo transacional, revisão direta e álbuns inteligentes.
- Dashboard progressivo com capacidade dos discos, composição, crescimento, saúde técnica, proteção e insights acionáveis.
- Catálogo SQLite com snapshots, agregados e índices testados com 100 mil e 500 mil mídias.

## Stack

- Tauri 2 e Rust
- React e TypeScript
- SQLite
- ExifTool, FFmpeg e FFprobe

## Desenvolvimento no Windows

Pré-requisitos: Node.js 22, Rust estável, Microsoft C++ Build Tools, WebView2 Runtime e Git LFS.

```powershell
git lfs pull
npm.cmd ci
npm.cmd run tauri dev
```

O modo navegador usa dados demonstrativos e não toca no sistema de arquivos:

```powershell
npm.cmd run dev
```

## Validação

```powershell
npm.cmd test
npm.cmd run build
cargo test --manifest-path src-tauri/Cargo.toml -- --test-threads=1
npm.cmd run test:browser # com o servidor Vite ativo
npm.cmd run test:frontend # revisão responsiva e busca, Vite ativo
npm.cmd run test:curation # Tauri/WebView2, mídias sintéticas; compilar frontend e executável antes
node scripts/smoke-desktop.mjs "C:\caminho\extraido\lumina.exe" # catálogo isolado
```

Os testes existentes são úteis, mas não cobrem ainda todos os gates de memória, endurance e árvore de processos exigidos para a 0.22.2. Consulte [TESTING.md](TESTING.md) e não interprete uma compilação verde como aceite de produção.

## Build

```powershell
npm.cmd run tauri build
```

Os artefatos locais são gerados abaixo de `src-tauri/target/release/bundle/` e não fazem parte do repositório.

## Privacidade e segurança

O processamento é local. Antes de abrir uma contribuição ou issue, remova caminhos pessoais, nomes de arquivos, coordenadas, metadados e trechos do catálogo. Consulte [SECURITY.md](SECURITY.md).

## Licença

Ainda não há uma licença de código aberto definida. Até que uma seja adicionada, todos os direitos sobre o código são reservados ao autor. Dependências e ferramentas de terceiros mantêm suas próprias licenças; veja [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
