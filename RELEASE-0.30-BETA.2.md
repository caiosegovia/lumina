# Lumina 0.30.0-beta.2 — beta privada local

**Atualização de 07/12/2026:** o código e os instaladores foram publicados no GitHub. Após experimentar a candidata, o usuário rejeitou a UX e suspendeu os testes pessoais. A revisão e a proposta de recuperação estão em [revisão de UX](docs/reviews/2026-12-07-ux/README.md). Os resultados técnicos abaixo permanecem registros de verificações; a candidata não tem aceite de experiência.

Data: 04/12/2026. Linha de desenvolvimento: `fix/fases-0-1`, sobre `929801f9e1ae7b0fe76a3ec43b40b6b7b5cf12b1`. Esta candidata consolida o desenvolvimento local posterior à beta.1. O manifesto de fontes acompanha o pacote; nenhuma publicação remota faz parte desta entrega.

Estado: **beta privada local empacotada e validada**, pronta para o aceite pessoal. Foram aprovados 205 testes de interface e 315 de Rust, além dos testes nativos no aplicativo instalado. Resultados e limites estão em `VALIDATION-0.30-BETA.2.md` e `VALIDATION.json` no pacote.

## Escopo desta beta

- Inventário global de fontes, cópias exatas por SHA-256, histórico de ocorrências e fontes offline.
- Revisão de capturas e versões, preservação explícita, comparação, curadoria em lote, bursts e desfazer.
- Plano de cópia com aprovação, verificação dos bytes e Biblioteca centralizada pesquisável.
- Tags hierárquicas, favoritos e álbuns da captura; exceções de tags/álbuns por versão com herança, busca e desfazer.
- Metadados de câmera e Google Takeout; correções no catálogo, conciliação e proveniência, sem regravar EXIF original.
- Exploração local por lugar/período, coleções por filtros e indícios de recorte/cor em fotos.
- Amostragem temporal de imagem/áudio para comparar vídeos, com pausa/retomada; sugestões continuam exigindo conferência humana.
- Backup local do catálogo, restauração assistida, agendamento opcional e retenção de pacotes automáticos.
- Execução na bandeja, retomada explícita, acompanhamento e avisos locais. A versão da beta fica identificada no painel do novo fluxo de fontes.

A conexão Google permanece implementada, mas **não faz parte do aceite desta beta local**. Não é necessário conectar uma conta para os testes propostos. Envios, recuperação e proteção com Google real exigem uma homologação própria.

## Pacotes e identificação

A versão lógica é `0.30.0-beta.2`; o recurso/instalador Windows usa `0.30.0-2` e o MSI registra `0.30.0.2`. O NSIS instala para o usuário atual; o MSI conserva o escopo de máquina do template padrão. O UpgradeCode MSI foi fixado ao valor que a beta.1 já usava, para preservar a identidade de atualização. Downgrades são bloqueados pelo instalador quando reconhecidos.

Os arquivos são gerados sem assinatura Authenticode. A integridade pode ser conferida em `SHA256SUMS.txt` e `MANIFEST.json`. O ambiente de teste já tem WebView2; a instalação em uma máquina sem o runtime ainda precisa de conferência. O instalador usa a configuração padrão de obtenção do runtime do Tauri.

O MSI foi instalado, aberto e removido nesta sessão com `ALLUSERS=2 MSIINSTALLPERUSER=1`, reutilizando a pasta de QA lembrada pelo instalador anterior. O executável instalado corresponde ao payload extraído do próprio MSI. A instalação padrão de máquina ainda precisa de homologação em ambiente próprio.

O executável recebe informação do tipo de pacote durante a montagem do Tauri. Assim, os hashes dos executáveis NSIS e MSI podem ser diferentes, embora venham da mesma compilação. Os instaladores e seus executáveis testados têm hashes próprios registrados na validação.

## Dados e atualização

As fontes permanecem somente leitura. O catálogo global usa o schema 16; sua atualização é transacional. O catálogo legado continua acessível e não é convertido silenciosamente no catálogo global. Favoritos/tags já existentes devem permanecer após atualizar.

Antes de usar um catálogo importante, crie um backup da organização e mantenha cópias independentes das mídias. O backup do catálogo não contém fotos/vídeos. Voltar a um programa antigo não converte um catálogo atualizado; para voltar a uma versão anterior, use uma cópia/perfil compatível, preservando o catálogo atual.

O lançador `Iniciar-teste.cmd` abre a cópia portátil com dados separados em `%LOCALAPPDATA%\LuminaBetaTests\0.30.0-beta.2`. Esse é o caminho indicado para a primeira conferência. Instalação e lançador isolado são alternativas de execução; o lançador não depende de migrar seu perfil habitual.

## Limites do aceite

Continuam pendentes: Google real, acervo pessoal completo de 1 TB, execução prolongada, assinatura e distribuição pública, aceite visual/operacional do usuário e cobertura de todos os codecs/equipamentos. A amostra real não prova suporte universal. A exibição de um toast pelo Windows depende das políticas do sistema; o registro de aceite da API é separado da confirmação visual.

Viagens/visitas geográficas e identificação DJI homologada ficam para entregas posteriores. Bursts e equivalência visual são sugestões para revisão. Não há descarte automático de versões nem exclusão de originais nesta beta.

Documentação técnica anterior: [catálogo, capturas e acervo](docs/research/2026-11-22-capturas-acervo.md). Roteiro da candidata: [validação da beta.2](VALIDATION-0.30-BETA.2.md). Distribuição usa os [instaladores Windows do Tauri](https://v2.tauri.app/distribute/windows-installer/).
