# Pesquisa: como conhecer e consolidar um acervo distribuído

Pesquisa realizada em **17/11/2026**, no fuso America/Sao_Paulo. Documento de estudo e proposta; não altera o contrato de produto nem implementa as próximas fases.

Direção posterior de Caio, na mesma data: seguir com a definição da evolução do Lumina, sem realizar o piloto sugerido neste estudo. A proposta de escopo e reaproveitamento está em [evolução do produto](2026-11-17-escopo-evolucao.md). A seção de experimento abaixo permanece como registro da recomendação anterior, não como próxima etapa.

## Problema confirmado por Caio

Fotos e vídeos distribuídos entre cartões, HDs, computador, celular e Google Fotos, aproximadamente 1 TB. É necessário conhecer o conjunto, distinguir cópias de versões, preservar o que importa, planejar a centralização e saber quando uma fonte pode ser liberada.

O resultado procurado é conseguir tomar essas decisões com evidência. A galeria é uma forma de consultar esse resultado.

## Método e limites

Foram consultados manuais oficiais, repositórios mantidos pelos projetos e trechos de implementação. A pesquisa compara modelos e possibilidades; não mede desempenho nem certifica as ferramentas para o acervo pessoal. Nenhuma ferramenta pesquisada foi instalada ou executada sobre arquivos pessoais. Não houve conexão com Google, upload ou remoção de mídia.

Foram inspecionados diretamente código e metadados públicos de Czkawka, immich-go e restic. Para digiKam, a referência vigente é KDE Invent: o espelho `KDE/digikam` do GitHub está arquivado e não deve servir de base atual. O acesso direto ao Invent retornou 403; a avaliação atual usa o manual e a indicação oficial do repositório. [Repositório indicado pelo digiKam](https://www.digikam.org/download/git/).

## Referências e o que aproveitar

| Referência | Evidência consultada | Aplicação proposta ao problema |
| --- | --- | --- |
| **VVV — Virtual Volumes View** | Catálogo pesquisável de volumes removíveis e organização virtual que reúne arquivos de discos diferentes. [Página do projeto](https://sourceforge.net/projects/vvvapp/) | O mapa deve continuar útil com os discos desconectados. Sua estrutura virtual pode ser diferente da organização física. |
| **digiKam** | Coleções locais, removíveis e de rede, com identidade e atualização de caminhos. [Manual de coleções](https://docs.digikam.org/en/setup_application/collections_settings.html) | Fontes são entidades persistentes; reconectar ou mudar um caminho não deve criar outro acervo por acidente. |
| **git-annex** | `whereis` apresenta localizações conhecidas, explicitando que não reconfirma os remotos a cada consulta. [Manual de whereis](https://git-annex.branchable.com/git-annex-whereis/) | Mostrar onde cada conteúdo foi observado e quando; um registro offline não equivale a uma verificação atual. |
| **PhotoStructure** | Agrupa variações para navegação e preserva arquivos distintos; igualdade binária evita nova cópia. [Modelo de deduplicação](https://photostructure.com/guide/what-do-you-mean-by-deduplicate/) | Distinguir o conteúdo preservado da versão escolhida para exibição. RAW, JPEG e edição podem pertencer ao mesmo grupo sem serem descartados. |
| **Czkawka** | Ferramentas distintas para duplicatas, imagens semelhantes e vídeos semelhantes; núcleo Rust independente da interface. [Guia do núcleo](https://github.com/qarmin/czkawka/blob/master/instructions/Instruction_Core.md) | Comparação por etapas, cache e candidatos explicáveis. Considerar o núcleo como candidato a um experimento de integração. |
| **immich-go** | Importação Takeout com associação de mídia e metadados; matchers e testes para convenções de nomes. [Matchmakers](https://github.com/simulot/immich-go/blob/bc54ad2485b3e9c9b7c751445a28083950ffec60/adapters/googlePhotos/matchers.go) | Tratar Takeout como uma fonte específica, com regras próprias e conflitos visíveis. |
| **Immich** | Revisão visual de semelhantes, preservação de múltiplos itens em uma pilha e transferência de metadados em certas resoluções. [Utilitário de duplicatas](https://docs.immich.app/features/duplicates-utility/) | A comparação precisa preservar organização e contexto, além dos bytes. Avaliar consequências da decisão antes de aplicá-la. |
| **restic** | Verificação estrutural e leitura de dados são verificações distintas; restauração é uma operação própria. [Integridade](https://restic.readthedocs.io/en/stable/045_working_with_repos.html#checking-integrity-and-consistency), [restauração](https://restic.readthedocs.io/en/stable/050_restore.html) | Proteção precisa indicar escopo e data da evidência e ter recuperação demonstrada. |

### Descobertas que mudam decisões

**Inventariar sem centralizar já é um modo válido de uso.** PhotoStructure permite navegar nas pastas existentes sem ativar cópia automática. Sua organização automática pertence ao plano PLUS. Isso o torna candidato para comparar uma solução pronta com o investimento no Lumina, sem concluir que atende toda a jornada. [Organização opcional](https://photostructure.com/getting-started/automatic-library-organization/).

**Contar cópias deve ter uma política.** git-annex permite estabelecer uma quantidade desejada e verifica condições antes de descartar conteúdo. Para o Lumina, a proposta é registrar separadamente cópias verificadas e independência dos dispositivos. A quantidade de pastas, sozinha, não resolve esse segundo requisito. [numcopies](https://git-annex.branchable.com/git-annex-numcopies/).

**Semelhança de vídeo exige avaliação específica.** O Czkawka documenta amostragem de quadros em janelas temporais, parâmetros de duração e cache. A própria documentação caracteriza o processo como heurístico. Para clipes de drone/celular, é preciso testar aberturas parecidas e gravações consecutivas antes de recomendar equivalência. [FAQ de vídeos](https://github.com/qarmin/czkawka/blob/master/instructions/FAQ.md).

**Agrupar não precisa significar eliminar.** Minha proposta é permitir uma versão preferida para consulta e preservar as alternativas. O usuário pode preferir uma edição para compartilhar e manter o original como material de preservação. Regras de tamanho, resolução ou quantidade de metadados devem aparecer como evidências, sem decidir sozinhas qual arquivo importa mais.

**O Takeout tem casos que uma pasta genérica não resolve.** Os testes de associação do immich-go incluem nomes truncados, sufixos numéricos e `supplemental-metadata`; sua implementação também trata o vídeo associado a Live Photo. Esses casos devem orientar uma matriz de fixtures do Lumina, sem supor que associação por nome simples basta. [Testes de associação](https://github.com/simulot/immich-go/blob/bc54ad2485b3e9c9b7c751445a28083950ffec60/adapters/googlePhotos/matcher_test.go).

**Uma galeria com bibliotecas externas não implica inventário global.** O FAQ do Immich distingue a deduplicação por hash em bibliotecas de upload de sua utilidade de semelhança visual. Não interpretei essas duas funções como equivalentes. Bibliotecas externas também têm regras próprias de caminho e leitura/escrita. [FAQ](https://docs.immich.app/FAQ/), [bibliotecas externas](https://docs.immich.app/features/libraries/).

## Google Fotos: entrada recomendada para o estudo

A Library API restringe listagem, busca e recuperação a conteúdo criado pelo aplicativo; a Picker API atende seleção explícita pelo usuário. Portanto, uma conexão que inventarie automaticamente toda a conta não deve ser premissa do projeto. [Mudanças oficiais nas APIs](https://developers.google.com/photos/support/updates).

O caminho inicial proposto é uma exportação Takeout. A documentação do Google confirma a possibilidade de exportar dados e informa que o download não os exclui do serviço. A exportação deve ser tratada como uma observação datada, com seus limites de cobertura. [Exportação oficial](https://support.google.com/accounts/answer/3024190?hl=pt-BR).

Primeiro experimento: uma pasta extraída de uma pequena exportação, preservando mídia e JSON, identificando pares inequívocos e separando ambiguidades. Leitura direta de ZIPs pode reduzir espaço temporário, mas é outro trabalho de implementação e não faz parte da proposta mínima.

## Solução proposta para o Lumina

Esta seção é uma síntese própria da pesquisa aplicada ao código local, não uma capacidade já entregue.

```mermaid
flowchart LR
    A[Conhecer as fontes] --> B[Confirmar cópias e relacionar versões]
    B --> C[Revisar um plano de centralização]
    C --> D[Copiar, conferir e demonstrar recuperação]
```

### 1. Entregar primeiro um mapa consultável

Abrir o aplicativo e cadastrar fontes sem definir pasta-mestre ou réplica. O catálogo de observações precisa permanecer acessível quando os discos de mídia estiverem offline. A estratégia de persistência deve manter uma autoridade clara e recuperação por snapshot; não criar dois catálogos concorrentes.

Cada fonte mostra nome, identidade conhecida, conexão atual, última observação, arquivos/bytes observados, cobertura e erros. Pastas sobrepostas precisam ser detectadas para evitar contagens em dobro.

O primeiro resultado útil seria responder: quais fontes conhecemos, quais faltam, quais conteúdos só foram vistos em um lugar e quais cópias já foram confirmadas. Tudo se refere às fontes conhecidas e às datas de análise, sem prometer completude sobre dispositivos ainda não cadastrados.

### 2. Construir evidência progressivamente

Inventário inicial lê estrutura e atributos; confirmação de conteúdo usa hash completo quando necessário. Um tamanho ou hash parcial pode selecionar candidatos, mas não comprovar igualdade. A interface distingue observado, candidato e confirmado.

Retomada, limites de memória e cobertura por execução devem existir desde esse inventário. Falhar na leitura de uma região não prova que seus arquivos desapareceram. Uma fonte desconectada mantém a última observação, marcada como desatualizada quando aplicável.

### 3. Separar quatro conceitos

| Conceito | Exemplo fictício | Consequência |
| --- | --- | --- |
| Ocorrência física | Uma foto em um cartão e o mesmo arquivo em um HD | Dois locais registrados. |
| Conteúdo exato | Ambos têm o mesmo SHA-256 completo | Uma identidade de conteúdo, sem perder os dois locais. |
| Relação entre versões | RAW, JPEG e edição da mesma captura | Relação revisável entre conteúdos distintos. |
| Evidência de proteção | Cópia em outro destino conferida em uma data | Informação sobre preservação, separada da preferência visual. |

Uma captura também pode ter arquivos complementares, como foto e vídeo de Live Photo ou metadados auxiliares. A relação não deve ser confundida com redundância.

### 4. Planejar antes de copiar

Gerar um plano que mostre conteúdos novos confirmados, alternativas que serão preservadas, itens dependentes de fonte offline, colisões de nomes e espaço estimado. Separar bytes conhecidos de estimativas e incluir temporários/reserva.

A consolidação reaproveita o motor de cópia verificada do Lumina, mantendo proveniência. A organização por ano/mês continua possível; data incerta deve ter tratamento explícito. Corrigir o catálogo não deve reorganizar arquivos silenciosamente.

### 5. Demonstrar recuperação antes de liberar fontes

Registrar destino e data de conferência. Em uma amostra, recuperar mídia e catálogo para um local separado e conferir o resultado. A liberação futura de espaço depende da política da fonte, do conteúdo atual e da proteção exigida. Neste estudo, o resultado dessa etapa é um checklist; não é uma implementação de remoção.

## O que reutilizar e o que investigar

| Decisão | Proposta |
| --- | --- |
| Motor atual do Lumina | Reutilizar cópia temporária, verificação SHA-256, deduplicação exata e trabalhos duráveis. |
| `sources` e `source_inventory` existentes | Usar como ponto de partida; evoluir cobertura, identidade e consulta global sem exigir conteúdo consolidado. |
| `assets` atual | Não usar `master_path` fictício para representar todo arquivo ainda na fonte; separar observação de consolidação. |
| Czkawka | Fazer uma prova pequena da comparação de versões antes de decidir entre dependência e implementação própria. |
| immich-go | Estudar parser, matchers e casos de teste; seu fluxo de upload documentado envolve um servidor Immich. Não presumir um importador independente pronto para embutir. |
| git-annex, VVV, digiKam e PhotoStructure | Adotar ideias de domínio e de jornada conforme o problema; não há decisão de incorporá-los como dependências. |
| restic | Comparar uso de uma ferramenta pronta para backup com extensão da réplica atual, depois de definir a experiência de recuperação. |

O manifesto de `czkawka_core` declara MIT. O repositório immich-go declara AGPL-3.0 e o restic declara BSD-2-Clause. Esses registros apenas identificam as licenças consultadas; eventual incorporação exige examinar o componente e suas dependências. [Manifesto do núcleo](https://github.com/qarmin/czkawka/blob/1cdc6a4373b6a626c3a306e455b79576357a0b41/czkawka_core/Cargo.toml), [licença immich-go](https://github.com/simulot/immich-go/blob/bc54ad2485b3e9c9b7c751445a28083950ffec60/LICENSE), [licença restic](https://github.com/restic/restic/blob/74f00280e21a67b6dd80de7a6b4a79db3b2770e5/LICENSE).

## Experimento para decidir o próximo desenvolvimento

Antes de expandir o Lumina, comparar a jornada desejada com ferramentas prontas em uma amostra controlada. PhotoStructure é candidato para agrupamento/organização e digiKam para coleções; Czkawka serve de referência para comparação. São alternativas de avaliação, não uma recomendação para instalar todas.

Montar três fontes de teste com algumas centenas de arquivos, incluindo cópias idênticas com nomes diferentes, nomes iguais com conteúdo diferente, original e recompressão, RAW+JPEG, arquivos complementares, vídeos consecutivos, uma edição e uma pequena exportação Takeout. Usar uma tabela de respostas esperadas.

| Pergunta de aceite | Evidência esperada |
| --- | --- |
| Consigo consultar as três fontes em sessões diferentes? | Catálogo persiste e indica disponibilidade e data. |
| Consigo distinguir cópia exata de versão? | Grupo mostra o tipo de relação e seu motivo. |
| Posso escolher uma versão e mudar de ideia? | Preferência reversível sem descartar alternativas. |
| Sei o que não foi analisado? | Cobertura incompleta e ambiguidades visíveis. |
| Sei quanto precisaria copiar? | Plano relaciona os itens aos bytes confirmados e pendências. |
| A repetição altera o resultado indevidamente? | Reanálise não duplica fontes/conteúdos nem perde decisões. |
| Consigo recuperar o que foi preservado? | Restauração de amostra e catálogo conferida. |

Se uma ferramenta pronta atender à jornada, adotá-la pode ser a maneira mais curta de resolver o problema. Se ficar faltando o mapa transversal com evidência e plano de ação, essa é uma justificativa concreta para o próximo incremento do Lumina.

O primeiro incremento proposto é o **mapa das fontes sem cópia obrigatória**, seguido da confirmação de duplicatas exatas entre fontes. Relações de versões entram com amostras e critérios próprios. Essa ordem é coerente com a fase 2 já descrita em `docs/PHASE-0-1-CONTRACT.md`; o estudo acrescenta referências e um teste de utilidade antes de ampliar a implementação.

## Referências de implementação inspecionadas

| Projeto | Revisão consultada | Arquivos |
| --- | --- | --- |
| Czkawka | `1cdc6a4373b6a626c3a306e455b79576357a0b41` | `czkawka_core/Cargo.toml`, `src/tools/duplicate/core.rs`, `src/tools/similar_videos/core.rs` e guias do núcleo/FAQ. |
| immich-go | `bc54ad2485b3e9c9b7c751445a28083950ffec60` | `adapters/googlePhotos/googlephotos.go`, `matchers.go`, `matcher_test.go`, `cmdFromGooglePhotos.go`, documentação Takeout e README. |
| restic | `74f00280e21a67b6dd80de7a6b4a79db3b2770e5` | `cmd/restic/cmd_check.go`, `cmd/restic/cmd_restore.go` e manuais. |

A inspeção foi dirigida às funções relevantes, não uma auditoria integral desses projetos. Os SHAs foram obtidos das APIs públicas do GitHub durante a pesquisa. A existência de código e testes externos não prova compatibilidade, desempenho ou ausência de erros no Lumina.
