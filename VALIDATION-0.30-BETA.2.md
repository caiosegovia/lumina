# Validação — Lumina 0.30.0-beta.2

**Estado em 07/12/2026:** UX reprovada pelo usuário e homologação pessoal suspensa. A [revisão comparativa](docs/reviews/2026-12-07-ux/README.md) registra as regressões e a recuperação proposta. As aprovações automatizadas abaixo são históricas e não validam a jornada de uso.

Data: 04/12/2026. Esta folha separa testes automatizados e aceite pessoal. A candidata é de uso local; não é uma declaração de estabilidade para todo o acervo.

## Resultado automatizado

**Aprovado para beta privada local.** O aceite pessoal abaixo continua pendente.

| Verificação | Resultado automatizado |
| --- | --- |
| Interface | 205 testes em 38 arquivos aprovados |
| Rust | 315 aprovados, 0 falhas; 8 testes ignorados pela suíte padrão, incluindo benchmarks que não foram repetidos nesta rodada |
| Compilação de produção | NSIS e MSI gerados; Clippy sem avisos e formatação aprovados |
| Dependências npm | 0 vulnerabilidades reportadas pelo audit |
| Aplicativo instalado | Curadoria, metadados/Takeout, versões, bursts, vídeo, cópia verificada e restauração após reiniciar aprovados |
| Acessibilidade automatizada | 32 auditorias em telas/temas, sem violações detectadas pelo axe; não substitui aceite humano |
| Biblioteca legada | 50 buscas, favoritos/tags, comparação, visualizador e encerramento aprovados |
| Ciclo da janela | Trabalho oculto, reabertura, bloqueio/liberação de suspensão, saída explícita e retomada somente após ação aprovados |
| NSIS real | Instalação da beta.1, atualização para beta.2, desinstalação e reinstalação aprovadas; catálogos e organização preservados |
| MSI real | Instalação com flags por usuário, abertura e remoção aprovadas; payload conferido. Escopo padrão de máquina não homologado |
| Ferramentas instaladas | 550 arquivos conferidos em cada instalador; ExifTool 13.59 e FFmpeg/FFprobe 8.1.1 executados |
| Mídias reais autorizadas | 40 arquivos, 438.693.923 bytes, 39 conteúdos únicos: 23 fotos, 12 RAW e 4 vídeos |
| Leitura e preservação | 39 previews e metadados disponíveis; 9 cópias centralizadas conferidas; backup/restauração e acesso offline aprovados |
| Visualizadores reais | JPEG, PNG, TIFF, CR2 e DNG abertos; os 4 MP4 reproduzidos com busca temporal |
| Integridade das fontes | Hashes dos 40 originais conferidos antes/depois; fontes de D: intactas |
| Isolamento | Perfil habitual preservado; lançador testado com catálogo separado |
| Diagnóstico | Lista permitida de logs aprovada; arquivos sentinelas de mídia, catálogo e credenciais excluídos |

A API de notificação aceitou o aviso, mas sua exibição visual pelo Windows não foi confirmada. Não houve operações em nuvem. O teste de codecs cobre somente a amostra escolhida.

O MSI reutilizou a pasta de QA lembrada pelo instalador NSIS. Foi testado com `ALLUSERS=2 MSIINSTALLPERUSER=1`; a instalação padrão para toda a máquina, uma máquina sem WebView2 e a atualização entre duas versões MSI não foram homologadas.

Os arquivos finais são identificados por `MANIFEST.json` e `SHA256SUMS.txt`. As fontes desta entrega foram congeladas em `source-snapshot.zip`, com `SOURCE-MANIFEST.json` e referência ao commit de base; isso não cria um commit nem uma publicação remota. Evidências com caminhos, mídias reais e capturas de tela pessoais permanecem privadas e não acompanham a distribuição.

## Primeiro teste com perfil separado

1. Confira os hashes do pacote com `SHA256SUMS.txt`/`MANIFEST.json`.
2. Extraia a pasta inteira, mantendo `Lumina-portable` e suas ferramentas. Abra `Iniciar-teste.cmd`.
3. Confirme **Lumina 0.30.0-beta.2** no painel do novo fluxo. Os dados deste lançador ficam em `%LOCALAPPDATA%\LuminaBetaTests\0.30.0-beta.2`, separados do perfil habitual.
4. Escolha **Começar pelas fontes**, crie o catálogo local e cadastre uma amostra de fotos/RAW/vídeos. Mantenha as mídias nas fontes; crie uma pasta exclusiva para o acervo de QA.
5. O lançador continua usando o mesmo perfil nas próximas aberturas. Para conferir outra instalação, use o instalador NSIS; o MSI conserva o escopo padrão de máquina e pode exigir administração.

## Aceite pessoal

Preencha cada resultado com `aprovado`, `reprovado` ou `não testado`.

| Caso | Resultado pessoal |
| --- | --- |
| Instalação normal e abertura pelo atalho | Não testado |
| Atualização preserva biblioteca existente, favoritos e tags | Não testado |
| Catálogo separado do lançador não altera o perfil habitual | Não testado |
| Inventário de JPEG, RAW, DNG e vídeos dos próprios equipamentos | Não testado |
| Comparação e escolha de preservação; burst permanece manual | Não testado |
| Tags/álbuns por versão: herdar, incluir, remover e desfazer | Não testado |
| Plano aprovado copia para pasta de QA e apresenta cópias conferidas | Não testado |
| Biblioteca, busca, data/hora sem deslocamento indevido e GPS | Não testado |
| Reprodução e busca em vídeos reais; limitações de codec explicadas | Não testado |
| Pausar, sair, reabrir e retomar; nenhuma retomada automática inesperada | Não testado |
| Fechar/ocultar mantém a tarefa na bandeja; sair encerra | Não testado |
| Aviso efetivamente visível no Windows, inclusive suas regras de silêncio | Não testado |
| Fonte offline conserva histórico; cópia central disponível continua abrindo | Não testado |
| Criar backup, preparar/restaurar e reabrir preserva organização esperada | Não testado |
| Claro/escuro, teclado e janela de 760×520 a 1400×1050 | Não testado |
| Escala Windows 125%/150% e tema de alto contraste real | Não testado |
| Desinstalar preserva dados; reinstalar permite continuar no mesmo perfil | Não testado |

Use primeiro uma amostra representativa. A validação completa de 1 TB e execução prolongada é uma etapa posterior. Viagens, identificação DJI homologada e Google real não são critérios de aceite desta candidata local.

## Recuperação

- Para fechar completamente, use **Sair do Lumina** no novo fluxo; fechar a janela pode deixá-lo na bandeja.
- Um backup da organização não substitui uma cópia independente das mídias.
- Em **Proteção e catálogo**, prepare uma restauração, confira o resumo e aprove a aplicação na próxima abertura. O catálogo anterior é preservado para recuperação.
- Não sobrescreva um catálogo atualizado com um banco avulso antigo nem tente converter o schema abrindo outro executável. Preserve as duas versões e use a restauração assistida compatível.
- Para repetir o teste com outra biblioteca, escolha outro perfil de QA. Mantenha o perfil anterior enquanto investiga o problema.

## Relato de problema

Informe versão exibida, Windows/escala, tela, ação, resultado esperado, resultado obtido e se a tarefa estava na bandeja. Anexe o texto do erro e o diagnóstico, quando disponível. Não é necessário enviar o acervo ou credenciais.

`Coletar-diagnostico.ps1` coleta somente os arquivos permitidos de diagnóstico do perfil separado. Os logs podem conter caminhos e nomes: revise-os antes de compartilhar. O coletor não inclui catálogos, fotos/vídeos ou arquivos de credenciais.

```text
Versão:
Windows / escala:
Modo: instalado ou lançador de teste
Tela / ação:
Esperado:
Obtido:
Reproduz após reabrir:
Formato / equipamento afetado:
Diagnóstico revisado:
```
