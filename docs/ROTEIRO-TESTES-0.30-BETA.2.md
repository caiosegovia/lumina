# Roteiro de testes — Lumina 0.30.0-beta.2

Preparado em 07/12/2026 para o desenvolvimento registrado em `6d6333c`, na branch `fix/fases-0-1`. Este roteiro descreve testes a executar; não declara que o aceite manual já ocorreu. O registro anterior está em [VALIDATION-0.30-BETA.2.md](../VALIDATION-0.30-BETA.2.md).

## Preparação — 15 minutos

1. Extraia integralmente o pacote local `artifacts/releases/Lumina-0.30.0-beta.2-windows-x64.zip`, se disponível, e confira seus hashes com o manifesto. Abra `Iniciar-teste.cmd`. Esse lançador usa `%LOCALAPPDATA%\LuminaBetaTests\0.30.0-beta.2`; ele reutiliza os dados dos testes anteriores nesse perfil.
2. Confirme a versão exibida no novo fluxo. Registre Windows, escala da tela, tipo de execução e caminho do perfil. Um pacote anterior ao commit só representa o código atual se seu manifesto de fontes corresponder; para testar exatamente o checkout, compile o desktop conforme a seção técnica abaixo.
3. Separe duas pastas de fontes de QA e uma pasta vazia para o acervo. Use cópias de 30 a 50 mídias: JPEG/PNG, RAW/DNG dos seus equipamentos, vídeos, duplicatas exatas entre as duas fontes e algumas versões editadas. Inclua datas próximas da meia-noite, imagens com GPS, uma sequência rápida e sidecars Takeout, se disponíveis.
4. Anote quantidade e tamanho das fontes e gere hashes antes da execução. Repita ao final: os originais devem permanecer idênticos.
5. Não conecte Google nesta rodada. Backup do catálogo e cópia das mídias são verificações distintas. Execute atualização, restauração e falhas de disco somente com dados de QA.

## Rodada essencial — 45 a 60 minutos

Execute na ordem. Se houver perda de organização, alteração de originais ou cópia incorreta anunciada como válida, registre a falha e interrompa o uso daquele perfil até investigá-la.

| ID | Ação | Resultado esperado |
| --- | --- | --- |
| T01 | Abrir pelo lançador e escolher **Começar pelas fontes**. Criar o catálogo de QA. | Versão beta.2 identificada; perfil habitual preservado; não exige conta Google. |
| T02 | Cadastrar e analisar as duas fontes. | Quantidades e formatos coerentes com a amostra; progresso termina ou informa erros identificáveis; nenhuma mídia é movida. |
| T03 | Conferir um arquivo idêntico nas duas fontes. Repetir a análise sem mudar as pastas. | Conteúdo idêntico reúne ocorrências; nova análise não multiplica os mesmos registros. |
| T04 | Abrir JPEG, PNG, RAW/DNG e vídeo. Reproduzir, pausar e buscar outro trecho do vídeo. | Prévia e metadados disponíveis nos formatos suportados; reprodução e busca funcionam ou informam uma limitação compreensível. |
| T05 | Comparar original e edição; escolher preservação e revisar uma sugestão de burst. | Decisão exige ação explícita; sugestão não elimina versões; escolha persiste após reabrir. |
| T06 | Aplicar tags, favorito e álbum a uma captura. Alterar uma versão, conferir herança e executar desfazer. | Busca encontra a organização; exceção fica na versão correta; desfazer preserva associações anteriores. |
| T07 | Corrigir uma data próxima da meia-noite com e sem offset; revisar GPS/Takeout, quando houver. | Calendário/horário seguem a correção escolhida; proveniência disponível; EXIF e bytes originais não são regravados. |
| T08 | Preparar um plano de cópia para a pasta vazia e conferir o resumo antes de aprovar. | Cópia começa após aprovação; destino e volume previstos são compreensíveis; conclusão informa verificação de bytes. |
| T09 | Abrir a Biblioteca central, buscar nome/tag e conferir uma mídia copiada. | Conteúdo copiado fica acessível e pesquisável; organização é mantida; hashes da cópia correspondem à origem. |
| T10 | Sair pelo comando **Sair do Lumina** e reabrir no mesmo perfil. | Catálogo, decisões e organização persistem; nenhum trabalho interrompido retoma sem ação. |

## Continuidade, proteção e recuperação — 30 a 45 minutos

| ID | Ação | Resultado esperado |
| --- | --- | --- |
| T11 | Durante uma tarefa com amostra suficiente, pausar e retomar. Depois sair com trabalho pendente e reabrir. | Estado acompanha a ação; retomada explícita continua sem corromper ou duplicar cópias. Se a tarefa terminar cedo demais, repetir com amostra maior. |
| T12 | Fechar a janela durante um trabalho; reabrir pela bandeja; depois usar **Sair do Lumina**. | Fechar mantém a tarefa conforme a configuração; reabrir mostra o progresso; sair encerra o processo. |
| T13 | Concluir uma tarefa com avisos habilitados e observar o Windows. | Aviso efetivamente visível ou ausência registrada com as regras de silêncio do sistema. Aceite da API sozinho não aprova este caso. |
| T14 | Com tarefa encerrada, desconectar uma fonte de QA removível; consultar histórico e abrir uma cópia central. Reconectar e analisar novamente. | Fonte aparece offline; histórico permanece; cópia central disponível abre; reconexão não cria ocorrências duplicadas indevidas. |
| T15 | Criar backup do catálogo, adicionar uma tag temporária e preparar a restauração do backup. Conferir resumo, aprovar e reabrir. | Restauração usa o ponto escolhido; tag posterior deixa de constar; catálogo anterior é preservado para recuperação; mídias não são alteradas. |
| T16 | Habilitar backup automático local, aguardar a condição configurada e conferir retenção. | Pacotes e estado correspondem à configuração; retenção atua apenas nos pacotes automáticos previstos. Registrar a duração real. |
| T17 | No fluxo legado, verificar réplica e tentar migrar para destino ocupado ou sobreposto à réplica. | Verificação aparece em Atividade; destino inválido é rejeitado antes da cópia; mestre original permanece disponível. |
| T18 | Em ambiente descartável, tornar uma fonte inacessível ou interromper uma cópia desconectando o destino de QA. | Erro visível e recuperável; não anuncia sucesso nem marca cobertura total com análise incompleta; original permanece intacto. Repetir após corrigir a causa. |

## Interface e instalação — 30 a 45 minutos

| ID | Ação | Resultado esperado |
| --- | --- | --- |
| T19 | Navegar em claro/escuro, janela 760×520 e 1400×1050, escalas Windows 125%/150% e alto contraste. | Texto legível; ações alcançáveis; nenhum controle essencial encoberto. |
| T20 | Abrir um diálogo por teclado, percorrer com Tab/Shift+Tab e fechar com Escape. | Foco permanece no diálogo e retorna ao acionador; fundo não recebe interação indevida. |
| T21 | Em perfil de QA separado, instalar NSIS, abrir pelo atalho e atualizar a partir da beta.1 com favoritos/tags cadastrados. | Versão correta abre; atualização preserva dados e organização; perfil isolado do lançador continua independente. |
| T22 | Desinstalar e reinstalar o NSIS, mantendo os dados de QA. | Remoção encerra adequadamente; reinstalação permite continuar no perfil preservado. |
| T23 | Em máquina/VM de QA, testar MSI no escopo padrão de máquina, atualização entre MSI e instalação sem WebView2 prévio. | Instalação e dependências funcionam no escopo proposto. Estes cenários não foram homologados no registro anterior; documentar separadamente. |
| T24 | Ao terminar, repetir hashes e contagem das fontes e consultar a biblioteca habitual. | Bytes/quantidades originais e perfil habitual preservados; nenhuma credencial ou mídia incluída no relato. |

## Verificações técnicas reproduzíveis

Na raiz do repositório, com Node/npm, Rust e dependências nativas do Tauri disponíveis. Em checkout novo, execute `npm.cmd ci`; obtenha também as ferramentas/fixtures versionadas com Git LFS.

```powershell
npm.cmd test
npm.cmd run build
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml -- --test-threads=1
npm.cmd audit --audit-level=moderate
npx.cmd playwright install chromium
npm.cmd run test:frontend -- --serve
npm.cmd run test:phase1 -- --serve
cargo build --manifest-path src-tauri/Cargo.toml
npm.cmd run test:curation
```

Execute cada comando conferindo o código de saída antes de continuar. O smoke de curadoria usa o aplicativo desktop e dados sintéticos; evidências ficam em `artifacts/`. Os testes ignorados pelo Rust devem ser contabilizados separadamente. As contagens históricas não substituem os resultados desta execução.

Para abrir o desktop compilado com um perfil próprio, em PowerShell:

```powershell
$previousData = $env:LUMINA_DATA_DIR
$previousWebview = $env:WEBVIEW2_USER_DATA_FOLDER
try {
  $env:LUMINA_DATA_DIR = Join-Path $PWD 'artifacts\qa-manual-beta2'
  $env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $env:LUMINA_DATA_DIR 'WebView2'
  Start-Process -FilePath (Join-Path $PWD 'src-tauri\target\debug\lumina.exe') -Wait
} finally {
  $env:LUMINA_DATA_DIR = $previousData
  $env:WEBVIEW2_USER_DATA_FOLDER = $previousWebview
}
```

Encerre com **Sair do Lumina** para concluir a espera. O modo `npm.cmd run dev` no navegador serve para conferir a interface demonstrativa; testes de arquivos, restauração e continuidade exigem desktop.

## Registro e critério de aceite

Para cada ID, registre `aprovado`, `reprovado` ou `não testado`, duração e evidência. Um cenário sem mídia/equipamento necessário permanece não testado. Para falhas, informe passos exatos, esperado/obtido, versão/commit, perfil, Windows/escala e se reproduz após reabrir. Revise logs antes de compartilhar.

```text
ID / resultado:
Versão / commit / pacote:
Windows / escala / perfil:
Passos:
Esperado:
Obtido / mensagem de erro:
Reproduz após reabrir:
Evidência revisada:
```

Aceite da rodada local: T01–T12, T14–T15 e T24 aprovados, sem falha de integridade nem perda de organização; registrar explicitamente quaisquer demais pendências. Esse aceite não libera distribuição pública. Google real, acervo completo de 1 TB, execução prolongada, codecs adicionais e os cenários de instalação ainda não executados exigem rodadas próprias.
