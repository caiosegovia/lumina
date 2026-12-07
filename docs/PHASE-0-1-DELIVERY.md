# Entrega local — fases 0 e 1

Execução autorizada por Caio em 07/11/2026, na branch `fix/fases-0-1`, sobre `v0.30.0-beta.1` (`929801f9e1ae7b0fe76a3ec43b40b6b7b5cf12b1`). Alterações disponíveis no workspace, sem publicação.

**Fase 0 é a definição das regras. Fase 1 é a correção do aplicativo existente.** O novo mapa de todas as fontes começa na fase 2. Por isso, esta entrega é percebida nas telas atuais, principalmente Atividade, Proteção, importação e ações da galeria.

```mermaid
flowchart LR
    A["Fase 0: regras e referência"] --> B["Fase 1: fluxo atual corrigido"]
    B --> C["Conferência pessoal com amostra"]
    C --> D["Fase 2: mapa de todas as fontes"]
    style A fill:#e2eee6,stroke:#2c7257
    style B fill:#e2eee6,stroke:#2c7257
    style C fill:#fff4da,stroke:#956016
    style D fill:#f4f3ee,stroke:#777
```

## O que foi entregue

A fase 0 está registrada no [contrato de produto e estados](PHASE-0-1-CONTRACT.md): base da release, integração futura com main, vocabulário, capacidades, interpretação dos desenhos, limites de segurança e amostragem para homologação.

| Área / achado da avaliação | Mudança implementada na fase 1 |
| --- | --- |
| Migração do acervo — R01 | Valida caminhos e sobreposição com acervo/réplica; rejeita destino ocupado; reserva e bloqueia antes da cópia. Retomada aceita somente a reserva da mesma migração. Bloqueia novos trabalhos durante a troca e mantém o mestre anterior. A interface atualiza o caminho após sucesso. |
| Verificação da réplica — R02 | Confere contra o hash do ativo e o destino configurado. Atualiza ativo, evidência da réplica e fila na mesma transação. Revalidação bem-sucedida restaura os estados de erro. |
| Leitura das fontes — R03 | Falha de enumeração/metadados interrompe a análise antes de reconciliar ausências. Não descarta silenciosamente uma subpasta inacessível. A abordagem é conservadora: o modelo detalhado de cobertura parcial fica para a fase 2. |
| Saúde — R04 | Indicador consulta a saúde real; informa desconhecido, erro ou atenção e permite repetir. A existência da pasta de réplica não basta para anunciar saúde quando há proteção pendente. |
| Falhas de abertura — R05 | Startup e visão geral exibem erro recuperável e botão de nova tentativa. |
| Observadores — R06 | Fechar a importação encerra polling e assinatura do painel, mantendo o trabalho durável. |
| Diálogos — R07 | Componente compartilhado com papel de diálogo, foco inicial, Tab contido, Escape, fundo inerte e retorno ao acionador. Aplicado aos modais de importação, recuperação, galeria e descoberta. |
| Datas — R08 | Edição manual preserva data/hora digitada, com offset opcional explícito. Exibição de captura acompanha o calendário armazenado; horários de execução continuam sendo instantes. A correção não move arquivos existentes. |
| Tags em lote — R09 | Uma chamada e uma transação para várias tags; um desfazer reverte as novas associações daquele clique, preservando as anteriores. |
| Pessoas — R10 | Retirada a instrução que encaminhava para uma associação inexistente na galeria; apresentação informa o limite atual. |
| Contraste | Tokens do tema claro e aviso de Proteção no tema escuro corrigidos, preservando a geometria da 0.30. |
| Dependências — R12 | Atualizações compatíveis de Vite, Vitest, undici e cadeia transitiva; gate de auditoria restabelecido. |
| Acompanhamento | Verificação da réplica e manutenção de proteção aparecem nas atividades com identidade própria. Retentativa usa a operação correta; trabalho interrompido volta a um estado retomável. Mensagens distinguem cópia verificada de proteção física independente. |

A divergência de main (R13) tem base e roteiro documentados; a integração remota ainda não foi executada. O uso de memória em acervos grandes (R11) continua no plano das fases seguintes. Não foi implementado inventário global, relação de versões, Takeout, conexão Google ou remoção de originais.

## Como conferir

Para ver as telas com dados demonstrativos, sem abrir seu catálogo:

```powershell
cd C:\Users\caiog\Desktop\DEV\lumina
npm.cmd run dev
```

Abra `http://localhost:1420`. Esse modo usa dados demonstrativos: ele serve para conferir as telas, enquanto as operações reais de disco pertencem ao aplicativo desktop.

1. **Topo:** confira o indicador de saúde e abra seus detalhes em Proteção.
2. **Atividade:** confira a organização da tela. Para os estados de verificação em execução, falha e conclusão, veja a [captura com operações sintéticas](../artifacts/phase-1/light-Atividade-operacoes.png); o modo demonstrativo não simula toda a fila nativa.
3. **Nova importação:** navegue por teclado, pressione Escape e confira o retorno do foco. Fechar o painel não cancela o trabalho.
4. **Biblioteca → seleção → tags:** confira o formulário de seleção e aplicação. A transação e o desfazer reais devem ser conferidos no desktop; o modo navegador não reproduz o histórico persistente do catálogo.
5. **Biblioteca → seleção → data:** confira a explicação do horário de captura e o campo opcional de offset.
6. **Proteção:** confira as informações de réplica e migração. A migração real deve ser homologada com uma biblioteca descartável antes do acervo pessoal.

Capturas e resultados automatizados estão em [artifacts/phase-1](../artifacts/phase-1/). Os [desenhos da jornada](reviews/2026-11-07/04-fluxo.svg) e o [wireframe do mapa](reviews/2026-11-07/05-wireframe.svg) continuam explicativos da proposta futura, sem sugerir que essa tela já exista.

Para conferir as operações reais com um perfil novo e isolado, o executável de teste local já foi compilado. No PowerShell, a partir da raiz do projeto:

```powershell
$env:LUMINA_DATA_DIR = Join-Path $PWD "artifacts\revisao-manual-fase1"
& .\src-tauri\target\debug\lumina.exe
Remove-Item Env:\LUMINA_DATA_DIR
```

Crie uma biblioteca de teste com pastas vazias de acervo/réplica dentro de `artifacts\revisao-manual-fase1` e use somente uma amostra. Nesse perfil, confira duas tags → um desfazer, data próxima da meia-noite com e sem offset, Proteção → verificar → Atividade e rejeição de migração para a pasta da réplica. Esse executável é um build de desenvolvimento local, não um instalador publicado.

## Validação

| Gate local | Resultado |
| --- | --- |
| `npm.cmd test` | 77 testes aprovados, 11 arquivos |
| `cargo test --manifest-path src-tauri/Cargo.toml -- --test-threads=1` | 157 aprovados, 2 ignorados, nenhuma falha |
| `npm.cmd run build` | TypeScript e build de produção aprovados |
| `cargo build --manifest-path src-tauri/Cargo.toml` | Executável Windows de teste compilado |
| `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check` | Aprovado |
| `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` | Aprovado |
| `npm.cmd audit --audit-level=moderate` | Zero vulnerabilidades reportadas na execução |
| `npm.cmd run test:frontend` | Oito dimensões de tela, temas claro/escuro e cores forçadas aprovados; busca e geometria preservadas |
| `npm.cmd run test:browser` | Visualizador aprovado em três dimensões de tela, com imagem e vídeo sintéticos |
| `npm.cmd run test:phase1 -- --serve` | Nove seções nos dois temas, mais atividades preenchidas: 20 estados sem violações axe WCAG A/AA/2.1 AA detectadas. Tab/Escape/retorno de foco e encerramento de polling aprovados |
| `node scripts/smoke-desktop.mjs src-tauri/target/debug/lumina.exe` | Perfil isolado: 5 arquivos de origem → 4 ativos; cópia, deduplicação, réplica, tags em lote/desfazer, datas, verificação visível, 50 buscas, visualização e encerramento aprovados. Original preservado |

Evidência de acessibilidade: [resultado JSON](../artifacts/phase-1/accessibility.json). Evidência desktop: [resultado do perfil sintético](../artifacts/phase-1/desktop-1794071009138/result.json). Registro consolidado e log Rust: [evidence-phase1](reviews/2026-11-07/evidence-phase1/).

Ambiente local: Windows, Node 24.18.1, npm 11.16.0, Rust/cargo 1.97.1. O CI permanece configurado para Node 22 e recebeu os gates de acessibilidade e Clippy; não foi disparado remotamente nesta entrega. Fixtures, perfis e mídias da automação ficam em `artifacts/` ou no diretório temporário; o acervo pessoal não é usado.

## Homologação e reversão

A conferência pessoal com formatos dos seus dispositivos, escala de aproximadamente 1 TB e casos de falta de espaço/unidade desconectada continua pendente. Os dois testes Rust ignorados são benchmarks/casos de execução específica e não estão cobertos pelo resultado da suíte padrão. Os testes automatizados de acessibilidade não substituem uma revisão humana completa.

Para descartar a experiência, feche o aplicativo/servidor de testes e preserve ou remova apenas os perfis sintéticos identificados em `artifacts/`. Para interromper uma migração real, mantenha o mestre antigo e retome pela reserva do destino; não exclua arquivos intermediários manualmente. Esta entrega não executou migração de catálogo pessoal nem alterou o esquema de tabelas. Antes de uma futura instalação, guardar configuração e snapshot do catálogo e homologar restauração; o histórico de ação `tags_batch` exige esta versão para o desfazer das novas ações.

O próximo desenvolvimento proposto é a fase 2, sujeito à aprovação: **mapear todas as fontes antes de decidir o que copiar**, incluindo uso inicial sem réplica obrigatória.
