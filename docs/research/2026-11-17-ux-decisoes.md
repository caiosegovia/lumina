# Proposta de UX: decisões sobre cópias e versões

17/11/2026. Proposta para discussão, sem implementação no aplicativo e sem etapa de piloto. Motivação explicitada por Caio: a usabilidade da tomada de decisão sobre duplicados, triplicados e outras versões é uma preocupação central. Caio confirmou lista visível com detalhe ao lado e permanência no grupo após confirmar; pediu classificar sequências como burst e preservar versões com metadados de edição, citando Photoshop/Lightroom. As demais regras abaixo são propostas, exceto onde retomam decisões já confirmadas na conversa.

Atualização em 19/11/2026: Caio confirmou redesenhar também a identidade visual, manter consulta e organização como escopo da Biblioteca e receber avisos agrupados no Windows. Os exemplos visuais anteriores continuam ilustrando interações; não constituem identidade visual aprovada.

## Unidade de trabalho

Revisar um conteúdo ou grupo relacionado, não uma longa sequência de caminhos. Quantidade de ocorrências não cria categorias diferentes de problema: duas, três ou vinte cópias exatas ficam reunidas na mesma versão. Cada versão tem suas próprias ocorrências.

Exemplo fictício:

| Conteúdo diferente | Ocorrências nas fontes | Sugestão revisável |
| --- | --- | --- |
| Foto original da câmera | 4 cópias idênticas | Preservar uma cópia central do conteúdo. |
| Edição com enquadramento diferente | 2 cópias idênticas | Preservar se relevante; oferecer comparação. |
| Redução para compartilhamento | 1 arquivo | Sugerir não centralizar, com evidência e possibilidade de ajuste. |

Sete arquivos observados viram três versões apresentadas; a escolha de original + edição resulta em dois conteúdos centrais e suas réplicas no Drive. As sete origens continuam registradas. Não significa que todos os arquivos de origem estejam prontos para exclusão nem que as duas versões sejam necessariamente da mesma captura: a relação precisa de evidência e pode ser corrigida.

## Separar decisões diferentes

1. **Cópias exatas:** informar igualdade por conteúdo e propor centralização única. Não pedir que o usuário escolha qual é visualmente melhor. A seleção da origem de leitura é uma decisão operacional: usar fonte acessível e íntegra, com possibilidade de ajuste. Empates não exigem intervenção. Se uma fonte falhar, revalidar outra; se nenhuma puder ser lida, manter pendente.
2. **Versões diferentes:** apresentar o que muda e permitir preservar uma, várias ou todas. Uma imagem maior ou um arquivo mais pesado não prova sozinho que seja original ou melhor. Separar evidência técnica de preferência editorial.
3. **Agrupamento duvidoso:** oferecer “São fotos diferentes”, “Manter ambas” e “Revisar depois”. Não forçar um vencedor. Para sequências/rajadas, presumir capturas distintas enquanto não houver evidência de derivação; Caio pediu a classificação própria de burst, detalhada abaixo.
4. **Arquivos complementares:** Caio confirmou preservar RAW+JPEG da mesma captura como conjunto. Cada formato mantém identidade de conteúdo/proteção; semelhança com o RAW não é motivo para dispensar o JPEG da câmera. Foto+vídeo de uma mídia composta exige associação própria; Caio não usa ou não sabe se possui esse tipo de mídia, portanto não há ausência comprovada nem demanda confirmada de reprodução do movimento.

Essas distinções podem ser filas/filtros de uma mesma área “Revisar acervo”, sem exigir navegação entre várias ferramentas para concluir o mesmo grupo.

## Burst, reduções e edições: esclarecimentos de Caio

### Sequências classificadas como burst

Caio confirmou que fotos em sequência serão classificadas como **burst**, com todas as capturas preservadas e possibilidade de escolher uma capa. A capa é uma preferência de apresentação do conjunto; não dispensa os outros integrantes nem implica gerar outra cópia da mídia. Cópias exatas de uma mesma captura continuam centralizadas uma vez, com suas ocorrências registradas.

Proposta de apresentação: linha “Burst · N capturas” na lista, com sequência no detalhe, ordenação de captura quando confiável e possibilidade de corrigir o agrupamento. Uma foto do burst pode possuir cópias exatas e versões editadas; essas relações são independentes e não devem se tornar um único grupo de duplicatas.

**Avaliação da capa em 20/11/2026:** Caio relatou que só havia o ponto de seleção visível e não entendeu a escolha da capa. A representação anterior foi insuficiente; não tratar esse retorno como mudança na política de preservar todas as capturas. Proposta aplicada ao exemplo: tornar a miniatura inteira clicável, destacar a escolhida com borda e rótulo “Capa do burst”, identificar as outras como “Usar como capa” e mostrar uma prévia da entrada agrupada na Biblioteca, com o arquivo usado e a quantidade de fotos. Exibir separadamente a preservação de todas as capturas e seu estado de inclusão no plano. Manter o controle nativo de escolha única acessível por teclado e foco após a troca; mudar capa mantém preservação e aprovação. Como o exemplo repete a mesma fotografia, informar essa limitação fora da interface do produto. A clareza da correção ainda precisa de avaliação de Caio.

Proposta de detecção: aproveitar identificador de sequência quando disponível; nos demais casos, combinar horário de captura, precisão/subsegundos disponíveis, dispositivo e semelhança visual como evidência de um burst provável. Não definir um limiar temporal arbitrário como decisão de produto, nem juntar capturas apenas por semelhança ou pelo nome. Data estimada pela modificação do arquivo, especialmente após exportação, não sustenta sozinha uma sequência de captura. Distinguir identificação explícita e agrupamento sugerido, permitindo separar/unir capturas após revisão.

### Mesma imagem com qualidade menor

Caio dispensaria cópias repetidas e versões da mesma imagem com qualidade menor. A interpretação operacional distingue igualdade binária de redução/recompressão: se os bytes são idênticos, a cópia não tem qualidade de imagem inferior; se a qualidade difere, são conteúdos distintos, mesmo quando a cena parece igual.

Sugerir não centralizar uma redução somente com evidência de relação e redundância: mesma captura/enquadramento, diferenças técnicas e ausência de alterações/metadados relevantes ainda não resolvidos. Expor os motivos e permitir ajustar. Dimensões, tamanho, taxa de bits e nitidez isolados não provam dominância de qualidade. Não aplicar uma regra universal de “guardar o maior arquivo”. RAW+JPEG continuam complementares, não uma redução automaticamente dispensável.

### Metadados de edição

Caio considera relevante preservar uma versão com metadados de edição, citando Photoshop ou Lightroom. Isso torna esses sinais parte da recomendação, inclusive quando a versão editada tiver resolução ou tamanho menor. A UI deve distinguir “referência ao programa encontrada” de “ajustes de edição identificados”; somente o nome do programa não comprova alteração visual nem relação de derivação.

Reaproveitar ExifTool, ampliando extração/persistência de campos de software, XMP, ajustes e proveniência onde existirem, com versão do extrator e evidência consultável. A leitura seletiva atual em `engine.rs`/`metadata.rs` não representa esse contrato completo. Não assumir suporte pronto apenas porque o executável ExifTool já acompanha o aplicativo.

Ausência desses campos não comprova ausência de edição. No Lightroom Classic, os ajustes podem estar somente no catálogo ou ser gravados em XMP; determinados RAW usam arquivos auxiliares separados. Versões recentes também podem usar auxiliares ACR. Essa é uma limitação da inferência a partir da mídia, não uma decisão de incorporar um leitor de projetos Adobe. [Metadados no Lightroom Classic](https://helpx.adobe.com/lightroom-classic/desktop/organize-photos-in-lightroom-classic/metadata-basics-actions.html), [auxiliares XMP/ACR](https://helpx.adobe.com/lightroom-classic/desktop/organize-photos-in-lightroom-classic/create-xmp-acr-files.html).

Caio confirmou que possui apenas originais e fotos/vídeos exportados. A gestão de projetos PSD/PSB, catálogos Lightroom e suas dependências não será objetivo deste ciclo. Isso reduz o escopo de preservação de arquivos de trabalho, mantendo a leitura dos metadados presentes nas mídias. O tratamento de JSON Takeout e de auxiliares que venham a ser encontrados continua separado; um arquivo fora do suporte não pode desaparecer silenciosamente do inventário nem ser classificado como pronto para exclusão por não ser mídia reconhecida.

**Vídeos — limite confirmado:** comparar cópias e recompressões do vídeo completo. Não incluir procura de trechos/cortes dentro de um vídeo maior neste ciclo. Um trecho pode continuar como conteúdo próprio; não sugerir dispensa por estar presumidamente contido em outro vídeo sem uma capacidade de comparação que sustente isso. A revisão deve explicar diferenças relevantes, inclusive de áudio/montagem quando detectadas, e manter pendências quando não houver evidência suficiente.

**Comparação visual de vídeos — decisão confirmada:** apresentar duas versões lado a lado, com reprodução e avanço sincronizados. Proposta: comandos comuns de reproduzir/pausar e deslocamento temporal, indicando indisponibilidade, atraso ou limitação de reprodução de cada versão. Evitar duas trilhas de áudio tocando simultaneamente por padrão, permitindo selecionar qual ouvir. Desvios de sincronização, diferenças de duração e limitações do formato não podem ser escondidos sob um resultado de equivalência. O visualizador serve à revisão humana e complementa as evidências do comparador; uma amostragem de quadros não comprova igualdade do vídeo completo.

**Edição sem identificação do editor — decisão confirmada:** havendo alteração visível, como recorte ou cor, apresentar como possível edição pendente da avaliação de Caio. Não sugerir dispensa apenas por ausência de metadados, nem incorporar automaticamente uma nova preferência de preservação. As sugestões podem ser aprovadas em lote quando efetivamente revisadas; os casos pendentes continuam distinguíveis dos decididos.

## Takeout: organização inicial

**Decisão confirmada por Caio:** importar arquivos e datas; reorganizar álbuns depois. O adaptador não precisará recriar automaticamente álbuns do Google Fotos no catálogo Lumina neste ciclo. A funcionalidade de álbuns do próprio Lumina continua aproveitável para organização posterior.

**Forma das demais fontes — esclarecimento confirmado:** as mídias estão em pastas comuns e cartões. O desenho de entrada usa arquivos acessíveis nessas raízes e o Takeout extraído; exploração interna de ZIP/RAR ou de backups proprietários de celular não entra como requisito deste ciclo. Itens inesperados devem ser identificados como fora da análise prevista, sem criar falsa cobertura integral.

A extração de datas/associação entre mídia e JSON, o registro de proveniência e o reconhecimento de conteúdo repetido entre pastas da exportação continuam necessários. Não importar a organização em álbuns não significa tratar cada cópia exportada como um novo conteúdo, ignorar o JSON ou perder o valor de data observado. O alcance da importação dos demais metadados precisa de contrato próprio, sem prometer migração integral da conta.

Caio não se lembra de ter corrigido datas/horários no Google Fotos. A interface não precisa presumir um acervo de correções declaradas, mas a ausência dessa lembrança não elimina conflitos. Uma divergência relevante deve manter evidência consultável e entrar no tratamento de datas quando necessário, sem bloquear todos os outros conteúdos resolvidos.

**Correções de relógio — escopo confirmado:** Caio não se lembra de conjuntos de capturas deslocados pelo relógio da câmera e informou que correções pontuais atendem por enquanto. Manter edição manual de data no catálogo, com valor observado, correção humana e histórico distintos; não acrescentar uma ferramenta específica de deslocamento por horas/dias em lote como requisito. A ausência de lembrança não comprova ausência de erros, e as ações de data já existentes continuam parte da base a avaliar. Uma correção no catálogo não reescreve o original; se afetar um destino físico proposto, atualizar o planejamento correspondente, sem movimentação implícita de arquivos já centralizados.

O papel futuro do Google Fotos permanece aberto por escolha de Caio. O fluxo não deve apresentar a importação do Takeout ou a cópia no Drive como migração concluída, retirada do Fotos ou liberação de espaço remoto já obtida.

## Hierarquia da informação

Primeiro nível: prévia, quantidade de versões e cópias, recomendação, motivo e ação. O usuário deve reconhecer a consequência sem abrir detalhes técnicos.

Segundo nível: comparação de duas versões escolhidas, dimensões, duração, recorte, sinais de edição, formato, data e diferenças de metadados relevantes. Permitir escolher mais de uma versão para preservar. Vídeo pode exigir comparação de trechos; quadros isolados não comprovam equivalência.

Terceiro nível: fontes, caminhos, nomes alternativos, integridade observada, disponibilidade e data da última análise. SHA-256 completo fica em detalhes; a interface principal diz “Conteúdo idêntico confirmado”.

**Uso desconectado — decisão confirmada:** Caio não precisa revisar com os discos desconectados. Não há requisito de gerar/manter prévias ampliadas apenas para viabilizar essa revisão. O catálogo continua preservando identidade das fontes, observações, hashes, metadados e decisões para comparação global e histórico. A indisponibilidade do disco não apaga o que foi analisado.

Uma comparação visual que exigir mídia indisponível deve pedir a conexão da fonte e manter o grupo pendente. Não exigir reconectar todos os discos para reconhecer uma cópia exata a partir de hashes já registrados: distinguir identidade observada de integridade atual e revalidar o que a execução exigir. Quando uma prévia normal em cache existir, identificá-la como tal; ela não prova disponibilidade ou integridade atual do original. Falta de prévia ou processamento incompleto não podem ser apresentados como igualdade confirmada.

Nomes e metadados associados às ocorrências continuam registrados mesmo que os bytes da mídia sejam iguais. Conflitos relevantes de datas/JSON entram como pendências próprias; não podem sumir sob o rótulo “duplicata resolvida”. Isso não implica reconstruir os álbuns de origem, dispensados da importação automática por Caio.

**Metadados complementares — decisão confirmada:** reunir informações compatíveis no catálogo e apresentar conflitos para Caio decidir. Mostrar o valor usado e sua origem, mantendo valores observados e correções humanas separados. A consolidação não reescreve os originais. Campos próprios de uma versão, como dimensões, codec, orientação e histórico de edição, precisam permanecer associados ao conteúdo correto; nem todo campo se torna propriedade comum da captura. Um conflito novo pode gerar revisão específica sem reabrir decisões independentes do grupo.

**Tags e álbuns — decisão confirmada:** aplicar à captura e às versões preservadas por padrão, permitindo exceções por versão. Na organização, indicar quando uma mudança vale para a captura inteira ou somente para a versão selecionada; não exigir repetir a mesma ação em cada arquivo. Essa associação compartilhada não inclui automaticamente outras capturas do mesmo burst. A troca da versão preferida deve manter as associações da captura e respeitar as exceções explícitas.

**Atribuição e categorias de tags — decisões confirmadas:** criação manual, aplicação em lote e categorias cuja busca inclui as tags subordinadas. Exemplo: numa hierarquia Animais → Pássaros, uma captura marcada apenas como Pássaros aparece ao selecionar Animais. Reconhecimento visual de assuntos para sugerir tags fica fora deste ciclo. A relação entre categorias será cadastrada, não deduzida automaticamente do significado dos nomes.

**Álbuns e coleções dinâmicas — decisão confirmada:** oferecer álbuns montados manualmente e coleções que se atualizam conforme os filtros salvos. Uma coleção Astrofoto de 2025 passa a incluir capturas que recebam a tag correspondente e tenham data nesse período. Reaproveitar o seletor de visões salvas e o diálogo de álbum inteligente já presentes em `src/Gallery.tsx`, além de `saved_views` no catálogo. Especificar a reavaliação no novo modelo de capturas, versões e categorias, com critérios visíveis. A coleção é organização virtual e não gera outras cópias físicas.

Atualização dinâmica de uma coleção e aprovação de um lote são comportamentos diferentes. Entradas novas numa consulta salva não podem entrar automaticamente em uma centralização, envio ou decisão de dispensa previamente aprovados. O resumo do lote identifica o conjunto e as evidências da aprovação; mudanças relevantes seguem a revisão prevista. A regra vale mesmo quando o lote foi inicialmente selecionado a partir de uma coleção dinâmica.

Proposta de funcionamento: indicar no filtro quando as subcategorias estão incluídas e distinguir as tags diretamente aplicadas das categorias pelas quais uma captura foi encontrada. A inclusão na busca não deve gravar todas as tags ancestrais na captura nem exigir aplicações repetidas. Resultados e contagens seguem a unidade de captura, evitando multiplicar a mesma foto por versões, ocorrências ou múltiplas tags correspondentes. Renomear, reorganizar e corrigir a hierarquia precisa preservar associações e evitar ciclos; detalhar gestão, desfazer e atualização das consultas na especificação de engenharia.

## Fluxo de revisão

**Biblioteca — decisão confirmada:** mostrar por padrão apenas o acervo já centralizado. Fontes e revisão dão acesso ao inventário completo, inclusive mídias ainda não centralizadas. A Biblioteca pode conter itens centralizados com proteção remota pendente, com estado explícito; não confundir centralização com proteção nem esconder pendências atrás de uma única ideia de “pronto”. A indisponibilidade de um disco gerenciado não remove seus conteúdos conhecidos do catálogo.

**Uso da Biblioteca — limite confirmado:** consulta e organização bastam neste ciclo. Não acrescentar a função de copiar/exportar seleções de mídias para outras pastas, programas ou compartilhamento. Continuam previstos o acesso às pastas quando disponível, a recuperação seletiva/completa e a exportação legível de organização/decisões, que têm outras finalidades.

**Uma entrada por captura — decisão confirmada:** a grade mostra a versão preferida e permite abrir as outras versões preservadas da captura. Não multiplicar os cartões da Biblioteca por versões ou ocorrências por padrão. O detalhe distingue original, RAW/JPEG, edição e suas fontes, sem esconder os estados de cada conteúdo. A escolha de apresentação não equivale a dispensar as versões que não estão na capa.

**Capa sugerida — decisão confirmada:** quando original e edição forem preservados, sugerir a edição como capa e permitir trocar. A versão que representa a captura na Biblioteca é uma preferência de apresentação; o conjunto preservado e a preferência técnica de uma substituição são decisões distintas. Proposta: registrar separadamente a capa escolhida pela pessoa e a sugestão do sistema, sem substituir uma escolha explícita quando aparecer novo original. Se houver várias edições sem uma escolha, mostrar qual foi sugerida e permitir ajustar, sem assumir que a última modificação identifica a edição final. A capa de um burst continua sendo outra relação, entre capturas.

**Busca e navegação — direção confirmada:** aproveitar período, viagem/evento, equipamento, nome de arquivo e fonte, incluindo geolocalização, que Caio lembrou já existir e precisar de melhorias e organização. Proposta: combinar busca e filtros com entradas por períodos, lugares e organização em tags/álbuns, sem criar bibliotecas independentes para cada entrada. Uma entrada por evento pode usar organização explícita; a resposta não aprova inferência automática de eventos, busca semântica ou um mapa interativo.

**Geolocalização — reaproveitamento conferido no código em 17/11/2026:** `src/Discovery.tsx` já apresenta lugares, períodos, busca nas descobertas, ação de nomear lugar e manutenção da resolução de nomes. `src/Gallery.tsx` possui filtro de presença de localização, exibição de coordenadas e detalhes geográficos, além de nomeação em lote. `src-tauri/src/discovery.rs` resolve nomes por metadados/ExifTool e bases locais, mantém nomes manuais e calcula grupos de lugares e viagens; a geração de viagens no backend não equivale a uma jornada completa de viagens na interface. A resolução atual consulta `assets` com GPS e `master_path`, portanto precisará ser adaptada ao inventário global e ao catálogo independente.

Melhorias a especificar: integrar lugares à navegação e aos filtros, preservar correções humanas, distinguir coordenadas observadas de nomes aproximados e manter a origem de cada informação. Na exibição consultada em `Gallery.tsx`, a origem manual não recebe rótulo próprio e cai na alternativa “Aproximada”; revisar a coerência entre origem e confiança. Um nome manual não prova precisão das coordenadas. Lugar da captura e disco/pasta onde está o arquivo são conceitos diferentes. Esses pontos foram identificados por leitura; não são correções implementadas ou uma validação completa do módulo.

**Entrada confirmada por Caio:** começar pelo cartão, HD ou pasta que deseja organizar ou liberar. A escolha da fonte delimita o trabalho apresentado, mas a comparação considera todas as fontes já analisadas e os conteúdos centrais conhecidos, inclusive registros de fontes desconectadas. A informação de cobertura deve continuar explícita; correspondências conhecidas não provam que todo o acervo foi analisado.

**Reconectar cartão conhecido — decisão confirmada em 20/11/2026:** mostrar o cartão conectado e aguardar o clique em “Atualizar análise”. Proposta de apresentação: nome/identidade conhecida, pastas cadastradas, última análise e pendências, distinguindo presença atual de resultados históricos. O reconhecimento da conexão não inicia a análise automaticamente nem pressupõe que o conteúdo antigo continue presente. Depois do clique, atualizar incrementalmente o escopo e apresentar cobertura/resultados progressivos. Novos cartões e identidade ambígua após formatação continuam com tratamento próprio; a resposta não define automação para outros tipos de fonte.

**Localizar mídias — necessidade confirmada:** nos discos internos, Caio precisa de uma busca porque as mídias estão espalhadas. Proposta: escolher o disco/escopo da busca, apresentar pastas encontradas com indícios de mídia e permitir selecionar o que entrará na análise. Distinguir localização inicial, confirmação dos conteúdos e decisão de preservação; mostrar falhas de acesso e cobertura incompleta. Encontrar uma pasta não inicia cópia ou upload. Planejar o reaproveitamento da enumeração sem tratar essa etapa como comparação de conteúdo já concluída.

**Destino físico — esclarecimento confirmado:** o primeiro acervo ficará em um disco externo separado de 1 TB. Não presumir que esteja vazio nem que todo o conteúdo caiba; o plano depende da capacidade livre medida.

**WhatsApp — organização confirmada:** pastas separadas no disco e no Drive, dentro da mesma biblioteca, para tudo que vier das pastas do WhatsApp. Caio pretende manter apenas o que é seu e limpar o restante; não inferir uma solicitação de classificação automática de autoria, nem autorização para o Lumina apagar arquivos. Essa é uma regra localizada de organização, apenas uma fração do escopo principal, conforme ressalva explícita de Caio. Proposta: usar a procedência conhecida para sugerir a classificação e permitir correção quando a origem não for identificável. A comparação com versões em outras fontes continua global. A separação não cria outro catálogo nem autoriza duplicar fisicamente um conteúdo idêntico; o plano deve explicar o destino único e as procedências quando um mesmo conteúdo aparecer em categorias diferentes.

Apresentar um resumo da fonte: conteúdos novos sem correspondência conhecida, cópias exatas encontradas em outros locais, grupos com sugestões de versões, bursts, pendências e decisões já registradas. Contagens diferenciam grupos, versões e arquivos nas fontes. “Analisado até agora” não se apresenta como cobertura integral.

**Muitas fontes — necessidade destacada por Caio:** fotos muito copiadas e com muitas versões são casos recorrentes esperados; a quantidade de fontes é sua preocupação mais específica neste momento. Caio informou 2 HDs, 4 ou 5 cartões de memória e 3 discos internos do PC: aproximadamente 9 a 10 dispositivos de origem. A quantidade de pastas e mídias não foi informada, nem um exemplo concreto. Proposta: resumir os conteúdos no grupo e abrir suas ocorrências por fonte sob demanda, sem transformar cada caminho em uma nova decisão de preservação. A apresentação precisa continuar permitindo identificar de onde ler e onde ainda existem arquivos.

**Avanço inicial — decisão confirmada:** trabalhar fonte por fonte, mantendo visível o que ainda não foi analisado. O resumo geral deve distinguir fontes conhecidas ainda não examinadas, análises parciais e conteúdo com decisões registradas. Não condicionar o início da centralização ao mapeamento de todos os dispositivos; descoberta posterior pode acrescentar versões e gerar revisão explicada, conforme regras de substituição.

**Revisar enquanto a análise continua — decisão confirmada:** Caio quer começar pelos itens com resultados suficientes, sem aguardar a conclusão de uma fonte grande. Manter cobertura e pendências explícitas. Proposta: preservar a posição da lista e as escolhas em revisão, sinalizar novas evidências e solicitar revisão apenas onde houver impacto. Novos arquivos ou membros não entram numa aprovação de lote anterior automaticamente; uma pré-condição alterada exige revalidação antes de executar. Mostrar a diferença entre um resultado disponível para revisão e uma análise de fonte integralmente concluída.

**Cartões reutilizados — rotina confirmada:** Caio esvazia/formata e usa novamente os mesmos cartões. Proposta: apresentar conteúdo atual e histórico de entradas/análises separadamente. Uma análise anterior concluída não torna novas mídias prontas para remoção; uma nova entrada não apaga a proveniência antiga. Reutilizar nomes como `IMG_0001.JPG` não identifica o conteúdo. Se a identidade após formatação for ambígua, pedir identificação sem juntar registros por nome ou letra de unidade. Não interpretar ausência dos arquivos antigos como prova de formatação ou exclusão manual.

**Organização das sugestões — decisão confirmada:** priorizar relações bem sustentadas na fila principal e separar sugestões incertas em outra fila, com acesso e quantidade de pendências visíveis. A separação não equivale a resolver, descartar ou ocultar definitivamente as suspeitas. Explicar as evidências e limitações de cada relação, sem exigir que Caio configure limiares técnicos; suspeita isolada não permite dispensar um conteúdo.

**Conteúdos novos — decisão confirmada:** fotos/vídeos analisados sem correspondência conhecida, suspeita de versão ou problema detectado entram como sugestão no plano. Caio revisa o resumo antes de executar; não é necessário selecionar cada item simples individualmente. Mostrar quantidade, bytes, destino proposto e exceções, com possibilidade de retirar conteúdos. “Novo” é relativo ao inventário conhecido e à cobertura efetivamente analisada, não uma garantia de exclusividade em discos ainda não examinados. Evidência incompleta, suspeita de versão ou falha não devem ser convertidas silenciosamente em inclusão já resolvida.

**Não incluir no acervo — decisão confirmada:** lembrar a escolha explícita para cópias binariamente idênticas encontradas em outras fontes e permitir reconsiderá-la depois. Oferecer ações distintas para retirar apenas do lote atual e para registrar que o conteúdo não deve ser incluído. Nome/caminho diferente não torna o mesmo conteúdo uma nova decisão; o registro de todas as ocorrências continua necessário. Por outro lado, bytes diferentes não herdam essa escolha apenas por semelhança ou relação com a mesma captura.

Proposta: mostrar esses conteúdos em um estado consultável de não inclusão, com motivo quando informado, data e histórico; permitir reconsiderar a decisão sem iniciar cópia ou upload. A decisão não exclui arquivos das fontes, não apaga cópias já centralizadas e não oculta seus registros de existência. O resumo da fonte pode indicar que a decisão daquele conteúdo foi tratada, mas deve mostrar separadamente que ele não foi centralizado/protegido. Não converter ausência de pendência de revisão em prontidão para exclusão manual.

A fonte selecionada é um recorte da mesma biblioteca, não um catálogo separado. Uma decisão sobre conteúdo compartilhado por várias fontes permanece global; o relatório de liberação continua mostrando as ocorrências específicas da fonte e suas condições. Não pedir novamente a mesma decisão apenas porque o grupo reapareceu a partir de outro disco. Novas versões ou mudanças de evidência podem exigir revisão, com motivo explícito.

**Layout confirmado por Caio:** lista visível à esquerda e detalhe do grupo selecionado ao lado. Cada linha identifica o grupo, resume cópias/versões e apresenta o estado da decisão. O detalhe abre com a sugestão explicada. Selecionar versões altera o resumo do resultado, mas não executa cópia. Confirmar adiciona a decisão ao plano e atualiza o estado na lista; a execução do plano é outra etapa. “Revisar depois” preserva o contexto e permite continuar os demais grupos.

**Clareza da explicação — retorno de Caio em 20/11/2026:** o exemplo textual de original de 24 MB, edição de 12 MB e redução de 2 MB ficou claro, condicionado a uma apresentação visual intuitiva. Esse retorno valida a compreensão da lógica apresentada, não o desenho completo nem a acurácia das sugestões. Proposta de critério visual: identificar rapidamente cada versão, o que será preservado e o resultado da escolha; manter comparação, motivos e locais acessíveis sem exigir leitura de todo o detalhamento técnico. Usar rótulos e seleção explícita, sem depender apenas de cor.

**Avaliação visual parcial — retorno posterior:** após confirmar a abertura do exemplo no navegador e receber o percurso do grupo “Original e edição” até “Adicionar escolhas ao plano”, Caio respondeu “ficou bom”. Registrar avaliação positiva desse primeiro grupo de revisão. Não estender a avaliação ao plano, execução, proteção, demais grupos ou aplicativo implementado; não inferir quais controles opcionais foram usados nem que todos os critérios foram verificados pelo usuário.

**Comparação de fotos — decisão confirmada:** abrir lado a lado, com zoom e movimento sincronizados para examinar a mesma região. Proposta de especificação: indicar escala e limites da prévia, sem tratar ampliação como ganho de detalhe; recortes, rotações ou diferenças de enquadramento exigem tratamento explícito de correspondência entre regiões. A sincronização de navegação não promete registro automático de imagens. Alternância e divisor são possibilidades secundárias, sem compromisso de implementação neste ciclo.

**Muitas cópias — decisão confirmada:** mostrar uma miniatura por versão, acompanhada da quantidade de cópias e de uma lista expansível dos locais. Consolidar apenas ocorrências com igualdade binária confirmada; versões visualmente semelhantes continuam distintas. A expansão mantém fonte, caminho e disponibilidade de cada ocorrência acessíveis, sem multiplicar decisões ou miniaturas por cópia idêntica.

**Corrigir falso agrupamento — decisão confirmada em 20/11/2026:** separar as capturas diretamente na revisão, lembrando a correção nas próximas análises e permitindo reconsiderar pelo histórico. Proposta de UX: selecionar as versões relacionadas incorretamente, mostrar a separação resultante e explicar os efeitos em decisões, metadados/organização e planos afetados. Preservar ocorrências e resultados físicos; informações de aplicação ambígua pedem revisão. A correção acompanha os conteúdos mesmo em outros caminhos/fontes e não é desfeita silenciosamente por nova análise ou por uma cadeia de semelhanças. Evidência nova pode gerar proposta explicada. A ação não permite tratar bytes idênticos como conteúdos diferentes.

**Vincular versões manualmente — decisão confirmada em 20/11/2026:** selecionar um original e uma edição que ficaram separados e ligá-los à mesma captura, com histórico e possibilidade de desfazer. Proposta de UX: mostrar os itens selecionados, a relação resultante e eventuais conflitos antes de confirmar. Identificar o vínculo como manual, manter as versões e seus locais distintos e deixar explícito que preservar, escolher capa e executar o plano são outras decisões. Conflitos com uma separação anterior, metadados, organização ou capa precisam de tratamento explícito; não ampliar o vínculo a outros grupos silenciosamente. Ao desfazer, mostrar os efeitos sobre decisões posteriores e planos, preservando as cópias já realizadas.

Comportamentos propostos para esse layout:

- Selecionar um grupo muda apenas o detalhe; manter a lista na posição atual e destacar claramente o grupo aberto.
- Guardar ajustes ainda não confirmados ao alternar entre grupos, distinguindo rascunho e decisão adicionada ao plano. O exemplo interativo mantém as escolhas entre os grupos; persistência real, indicação explícita de rascunho e recuperação após reinício ainda exigem implementação.
- Não remover ou reordenar o grupo sob o ponteiro imediatamente após confirmar/adiar. Manter a estabilidade da lista durante a sessão e oferecer atualização deliberada dos filtros, caso o item deixe de corresponder à seleção atual.
- Distinguir seleção para lote de abertura do detalhe: checkbox compõe o lote; clicar na linha abre o grupo. A aplicação por lote continua restrita ao conjunto e às evidências revisadas.
- Manter versão a preservar separada da cópia de origem usada para leitura. Abrir detalhes das origens não muda automaticamente a escolha de conteúdo.
- Em janelas estreitas, empilhar lista e detalhe de forma legível. O alvo principal segue Windows desktop; essa adaptação não inclui aplicativo móvel.

**Comportamento confirmado por Caio:** manter o grupo aberto após confirmar, para conferir o resultado; ele escolhe o próximo na lista. Exibir resultado e desfazer sem avançar automaticamente nem remover o grupo da posição em que estava.

Persistir decisões, histórico e motivo; oferecer desfazer. Desfazer seleção de preservação não apaga arquivos já centralizados nem desfaz silenciosamente um upload. Se a execução já aconteceu, uma nova preferência gera revisão do plano e informa os conteúdos existentes.

## Quando surge uma versão superior

**Resultado e autorização confirmados:** se uma redução foi centralizada por ser a única versão conhecida e depois aparece o original com melhores atributos, Caio quer substituí-la pela melhor versão mediante proposta explicada e aprovação individual ou em lote. Não há autorização de promoção automática das candidatas. O exemplo anterior de preservar a decisão não deve cristalizar para sempre uma escolha feita com informações incompletas.

Proposta de interação: mostrar o grupo como “Versão superior encontrada”, com antes/depois, diferenças relevantes, motivo da recomendação, decisão anterior e o que muda no plano. A confirmação pode ser feita em lote quando aplicável. Manter casos ambíguos para revisão e registrar o conjunto/evidências que sustentou a escolha aprovada.

“Melhores atributos” não significa maior arquivo ou maior número de pixels isoladamente. A substituição pressupõe relação suficientemente sustentada com a mesma captura e ausência de diferenças editoriais/metadados relevantes que justifiquem preservar ambas. Edições relevantes continuam preserváveis; capturas de burst e arquivos complementares não são eliminados por esse mecanismo. A comparação precisa explicar ganhos, conflitos e incertezas, em vez de inventar uma pontuação universal de qualidade.

Proposta de execução: confirmar/centralizar a nova mídia, verificar a cópia e a proteção exigida e atualizar a preferência de preservação registrada, preservando proveniência e histórico. A representação na Biblioteca respeita a capa escolhida explicitamente e a regra confirmada de sugerir uma edição preservada; encontrar um original superior não força a troca da capa. A versão antiga pode ficar marcada como superada, com seu estado físico explícito. A retirada dos arquivos antigos continua sujeita ao roteiro de exclusão manual deste ciclo; promover a nova versão não pode ser apresentado como espaço já liberado. A UX deve explicar a continuidade das associações de organização e as exceções, sem transportar silenciosamente propriedades específicas de um arquivo para outro.

Caio pretende organizar pelo Lumina, mantendo os arquivos do acervo estáveis. Detecção de alteração externa inesperada continua necessária; edição/renomeação por outras ferramentas não será a jornada principal. Quando houver divergência, atualizar as evidências e dependências antes de reutilizar uma decisão ou declarar proteção atual.

## Trabalho em lote

Caio já escolheu sugestões explicadas com aprovação em lote e ajuste por grupo. Não pedir novamente essa preferência.

**Organização dos lotes — decisão confirmada:** dentro da fonte escolhida, separar lotes pelo motivo da sugestão, como cópias idênticas, reduções redundantes e possíveis edições. Cada grupo continua inspecionável e ajustável. Separar por motivo não autoriza aprovar casos inconclusivos: possíveis edições sem escolha resolvida continuam pendentes, e sugestões incertas mantêm sua fila separada. Na especificação, evitar aprovação duplicada do mesmo grupo quando houver mais de um motivo relacionado.

O resumo do lote deve distinguir inclusão de conteúdos novos, centralização única de cópias exatas, preservação de versões relevantes, burst completo e substituição aprovada de uma redução. O caso duvidoso pode ficar fora sem impedir os demais. Selecionar um grupo para consultar detalhes não o adiciona automaticamente ao lote; o checkbox do lote e a abertura do detalhe têm efeitos distintos.

Os totais apresentam conteúdos a preservar e bytes a copiar, diferenciados das ocorrências nas fontes, dos bytes de upload e de qualquer espaço potencial de limpeza. Uma versão antiga já centralizada continua ocupando espaço até sua retirada manual, mesmo que tenha sido aprovada uma nova preferida. O cálculo real precisa descontar cópias válidas já existentes e considerar capacidade por destino.

**Resumo inicial — decisão confirmada:** abrir o resumo pela visão por fonte, distinguindo o que entra no acervo, o que já existe e o que fica pendente. Destinos, espaço e arquivos continuam consultáveis. Mostrar a contribuição por fonte sem somar novamente o mesmo conteúdo presente em várias delas.

**Bloqueios explicados — correção da avaliação:** Caio aprovou um plano que mostrava 0 MB a copiar e não compreendeu por que a execução continuava desabilitada. O exemplo foi corrigido para informar “Nenhuma cópia necessária” quando todos os conteúdos escolhidos já estão centralizados, explicar o motivo ao lado da ação e indicar revisão de itens pendentes ou preparação de proteção. Aplicar esse critério ao produto: ações indisponíveis devem ter motivo e próximo passo visíveis, distinguindo ausência de operações, falta de aprovação e tarefa em andamento. Não habilitar uma cópia redundante para aparentar progresso.

Fluxo proposto para aprovação: montar o lote com IDs/evidências definidos → inspecionar ou ajustar grupos → conferir conteúdos, destinos e pendências → aprovar as escolhas → planejar/executar conforme as condições disponíveis. Alterar uma escolha relevante após aprovação exige uma nova revisão do plano afetado; navegar entre grupos não invalida a aprovação.

O exemplo interativo de aprovação da conversa usa dados fictícios para tornar esse comportamento discutível. Ele mostra seleção do lote, consulta de grupos, ajuste de versões, capa de burst e aprovação/desfazer locais. Não representa varredura real, execução de cópia, comprovação de superioridade de fotos, cálculo real de capacidade ou integração com a nuvem; não foi incorporado ao aplicativo.

- Preparar lotes por regra compreensível: por exemplo, “cópias exatas: centralizar uma vez”, com fontes/período/filtros explícitos.
- Para versões, agrupar sugestões por motivo; expor exceções, itens com evidência insuficiente e conflitos. Uma regra baseada só em maior arquivo/resolução não basta para dispensar alternativas.
- Mostrar quantidade de grupos e conteúdos a preservar, o que ficará pendente e destino/espaço calculado. Espaço potencial na fonte fica separado de espaço pronto para liberação manual.
- Permitir inspecionar qualquer grupo, retirá-lo do lote ou alterar suas escolhas. A aprovação se aplica aos IDs e à revisão de evidência apresentados, não a novos grupos que aparecerem depois sob o mesmo filtro.
- Confirmar o lote com um resumo legível e permitir desfazer as decisões enquanto aplicável, com o limite de execução explicado acima.

Atalhos são complemento da interação visível: anterior/próximo, preservar, adiar e desfazer, com indicações na interface e sem ativação durante edição de texto. Todo fluxo deve funcionar por teclado; foco e mensagem de resultado precisam acompanhar a decisão.

**Desfazer e histórico — decisão confirmada:** oferecer “Desfazer” para decisões recentes e um histórico consultável para revisar escolhas antigas. Proposta de UX: identificar a escolha anterior, a atual e o que será afetado ao reconsiderar, levando em conta operações e decisões posteriores. Revisar uma decisão não exige voltar o catálogo inteiro e não desfaz automaticamente cópias, uploads ou exclusões manuais. Preservar resultados físicos e histórico; revalidar planos afetados e apresentar operações adicionais para aprovação quando necessárias.

## Jornada completa por fonte: proposta consolidada

| Etapa | O que Caio encontra | Consequência e continuidade |
| --- | --- | --- |
| Escolher a fonte | Cartão, HD ou pasta, com identidade e última análise conhecidas. | Iniciar/atualizar inventário; a fonte é um recorte do catálogo global. |
| Acompanhar a análise | Cobertura, itens já confirmados, pendências e falhas, com progresso por etapa. | Produzir resultados progressivos e reutilizar análises válidas; não declarar cobertura total antes de concluir. |
| Revisar | Lista de grupos à esquerda, detalhe ao lado, sugestão e razões. | Casos simples entram sugeridos; ajustes ficam registrados; conteúdos duvidosos podem aguardar. |
| Conferir o lote | Conteúdos e versões selecionados, substituições propostas, destinos, bytes, capacidade e itens fora do lote. | Inspecionar/ajustar qualquer grupo e aprovar o conjunto explicitamente apresentado. Não incorporar novos grupos à aprovação por coincidirem com um filtro depois. |
| Executar | Operações aprovadas, resultados por item e motivos de espera/falha. | Revalidar pré-condições, copiar/verificar e retomar trabalho persistido. Continuar na bandeja quando a janela for fechada; concluir um item não depende de resolver todos os outros. |
| Proteger no Drive | Ação separada de Caio para iniciar o envio após a cópia física; envio, conferência e eventual recuperação distinguidos. | Mostrar a fila aguardando início de envio e atualizar evidência remota por conteúdo. Falta de espaço, conexão ou verificação mantém o item pendente. Centralização não equivale a proteção. |
| Consultar a Biblioteca | Acervo centralizado, incluindo estados de proteção e disponibilidade. | Uma entrada por captura, com capa sugerida pela edição preservada e troca manual; respeitar escolhas explícitas. Manter versões, burst e histórico acessíveis. Uma versão superada ainda existente precisa continuar encontrável para gestão. |
| Recuperar do Drive | Escolha de arquivos, períodos ou acervo completo, destino e espaço necessário. | Proposta: apresentar o plano de recuperação, baixar e verificar os conteúdos, sem sobrescrever arquivos divergentes silenciosamente. Distinguir recuperação das mídias e restauração do catálogo. |
| Liberar espaço manualmente | Lista por fonte e relatório exportável com condições/evidências, acesso à pasta e pendências. | Caio faz a exclusão; o Lumina não apaga neste ciclo. Atualização posterior registra o que foi observado sem confundir ausência, exclusão declarada e proteção atual. |

Essa sequência é o desenho do produto real, não uma etapa de piloto. Não exige que todas as fontes sejam analisadas no mesmo dia nem que todo o lote esteja pronto ao mesmo tempo. Quando uma aprovação depender de comparações visuais indisponíveis, a fonte necessária é solicitada e o grupo pode permanecer pendente.

O exemplo de lote foi conferido no navegador para composição/remoção de itens, totais fictícios, abertura de detalhes sem selecionar, ajuste de versões, preservação completa do burst ao mudar capa, exclusão do caso pendente, aprovação/desfazer e largura de 320 px. Essa validação do exemplo não verifica os algoritmos de mídia nem substitui testes e aceite da implementação Tauri.

## Fechar a janela e sair

**Decisão confirmada por Caio:** fechar a janela pelo X mantém o Lumina trabalhando na bandeja do Windows, com opção explícita de sair. A janela passa a ser uma visualização do trabalho persistido; abri-la novamente reconstrói o estado da operação existente, sem criar outro trabalho.

**Notificações — decisão confirmada:** avisar pelo Windows quando uma etapa terminar ou precisar de intervenção, agrupando os avisos. Proposta: comunicar um resumo por etapa/lote e o motivo concreto de intervenção, sem emitir uma notificação por arquivo ou repetir indefinidamente o mesmo impedimento. A consulta ao aviso abre o contexto correspondente; resultados e pendências continuam no acompanhamento persistido do aplicativo. A conclusão da cópia física pode informar que o envio remoto aguarda início, respeitando a separação confirmada, sem iniciar upload ou tratar o aviso como aprovação.

**Suspensão automática — decisão confirmada:** enquanto análises, cópias, uploads ou conferências estiverem em execução, o Lumina deve evitar a suspensão automática e permitir que a tela apague normalmente. Proposta: indicar esse estado no acompanhamento, usar uma solicitação temporária vinculada à execução e liberá-la quando todas as tarefas estiverem pausadas, concluídas ou encerradas. Espera indefinida por disco/rede não equivale a tarefa executando. Não mudar permanentemente o plano de energia nem contrariar suspensão/desligamento solicitados pela pessoa; retomada após interrupção continua necessária.

Proposta de comportamento: menu da bandeja com abrir Lumina e sair, identificação de atividade/pendência e acesso ao acompanhamento. “Sair” encerra de forma controlada, persiste o que for necessário e permite retomar ao reabrir; não apresentar fechamento da janela como pausa. Não prometer continuar trabalhando com o computador desligado/suspenso. Recuperação após encerramento forçado continua necessária.

Isso exige implementação nativa além das filas já existentes. Na leitura atual de `src-tauri/src/lib.rs`, `RunEvent::Exit` cancela descoberta e pede shutdown do gerenciador; não foi encontrado o fluxo de bandeja/fechamento da janela nos arquivos consultados. Acrescentar ícone/menu, tratamento de fechamento e reabertura, identificação de sessão única e reconciliação da fila, sem substituir o encerramento real por um processo oculto impossível de sair.

## Decisão, execução e proteção

**Falhas durante a execução — decisão confirmada:** manter os itens independentes em andamento e reunir os problemas para resolução posterior. Explicar o item afetado e suas operações dependentes bloqueadas; uma falha compartilhada pode suspender todos os itens que dependam da mesma condição. O resultado parcial deve separar concluídos, pendentes e falhas e permitir retomar o trabalho afetado após tratar a causa.

Mostrar estados independentes: decisão de preservação, centralização, réplica remota e prontidão para exclusão manual. Um único selo “Resolvido” ou “Protegida” não descreve todas essas condições.

**Início da proteção — decisão confirmada:** Caio quer concluir a cópia física e iniciar o envio à nuvem em outra etapa. O encerramento de uma centralização deve mostrar os itens centralizados e os que aguardam envio, oferecendo a ação de proteção sem executá-la automaticamente. O conector considera uma única conta Google, conforme confirmação. A escolha do modo discreto/intenso não muda essa separação nem autoriza upload.

**Falta de espaço no Drive — decisão confirmada:** sugerir a prioridade pelo conteúdo das fontes que Caio quer liberar e apresentar a seleção para revisão antes do envio. Proposta de UX: mostrar conteúdos únicos, bytes necessários, capacidade disponível e pendências restantes por fonte, inclusive quando um conteúdo atende várias fontes. A seleção sugerida não inicia upload e proteção parcial não permite declarar uma fonte inteira pronta para limpeza manual.

**Papel do Drive e recuperação — decisões confirmadas:** o Drive serve à proteção e recuperação; para consultar mídias no Lumina, Caio conecta o disco do acervo. Não prever streaming dos originais a partir da nuvem neste ciclo. A recuperação deve permitir selecionar arquivos ou períodos e também restaurar o acervo completo. Proposta de UX: mostrar seleção, destino, capacidade e resultados verificados, distinguindo mídias, organização e restauração do catálogo. Uma recuperação seletiva de arquivos não deve substituir o catálogo inteiro nem sobrescrever conteúdo divergente sem uma decisão explícita.

**Versões anteriores do catálogo — decisão confirmada:** Caio quer escolher entre os backups disponíveis, incluindo anteriores ao mais recente. Proposta de UX: listar data, versão e compatibilidade, destacar o mais recente e explicar que tags, álbuns, organização e decisões voltarão ao momento escolhido. Validar o backup e preservar o catálogo atual antes da troca; depois, mostrar a reconciliação com os arquivos e as cópias remotas atuais. Não apresentar verificações históricas como conferências atuais nem retomar automaticamente trabalhos restaurados. Essa ação não apaga nem recria mídias; histórico disponível depende da política limitada de retenção, ainda a especificar.

**Nomes em conflito na recuperação — decisão confirmada:** preservar o arquivo existente e recuperar o conteúdo diferente com nome alternativo, registrando o conflito e o caminho final no resumo. Reutilizar apenas conteúdo idêntico conferido. Proposta de especificação: resolver também colisões com o nome alternativo e reconciliar tentativas interrompidas antes de criar outro arquivo. Não apresentar o arquivo original do destino como restaurado nem mover/apagar conteúdo para resolver o nome.

**Conferências posteriores — decisão confirmada:** executar conferências periódicas enquanto o Lumina estiver aberto, com acompanhamento e pausa, para acompanhar a integridade do acervo após a organização. A execução na bandeja faz parte dessa disponibilidade; o aplicativo não trabalha com o PC desligado. Proposta: usar o orçamento de recursos e os modos discreto/intenso, registrar escopo, método, revisão e data de cada resultado, retomando o que ficou pendente. Disco desconectado, falha de acesso ao Drive e verificação antiga são estados diferentes de corrupção ou perda comprovada. A periodicidade e a cobertura serão especificadas tecnicamente; conferir alguns itens não renova a evidência dos demais.

Essa rotina não inicia envio de conteúdos novos nem altera a decisão confirmada de iniciar o upload em etapa separada. Se houver divergência, apresentar conteúdos afetados, evidências e opções de tratamento; não sobrescrever a cópia saudável, propagar remoções ou executar restauração/reparo silenciosamente. Planejar verificações remotas e possíveis downloads com consumo visível e controles de pausa, sem prometer releitura integral frequente de toda a nuvem.

Caio adiou a escolha sobre ampliar a capacidade da nuvem até conhecer o volume real. O resumo do plano deve mostrar bytes selecionados, a enviar, espaço efetivo e eventual déficit. Não solicitar uma contratação antecipada nem apresentar proteção parcial como se cobrisse todo o acervo. Itens ainda sem réplica continuam claramente pendentes; os demais podem avançar conforme as condições atendidas.

É permitido escolher o que preservar antes da proteção. O bloqueio por falta de cópia/replica aplica-se à prontidão de exclusão, não à escolha editorial. Os conteúdos resolvidos podem avançar enquanto outros ficam pendentes, conforme escolha confirmada.

O relatório distingue:

- cópia exata com conteúdo preservado e evidências válidas;
- versão diferente explicitamente dispensada pelo usuário, sem alegar backup idêntico de seus bytes;
- conteúdo explicitamente não incluído, com sua proteção real informada; a decisão sozinha não atende ao requisito de prontidão para exclusão;
- itens sem identidade/conferência suficientes;
- fonte offline ou evidência antiga que exige atualização.

Não estimar economia multiplicando cegamente ocorrências: fontes sobrepostas, exportações repetidas e caminhos que representam o mesmo arquivo físico podem supercontar. Uma réplica gerenciada de proteção também não deve virar automaticamente candidata a limpeza.

## Roteiro para exclusão manual

**Forma confirmada por Caio:** consulta no Lumina, com lista por fonte, acesso à pasta e relatório exportável. O aplicativo orienta a ação manual; não executa a exclusão neste ciclo.

**Resumo da fonte — decisão confirmada:** apresentar cobertura e pendências que expliquem o resultado global do trabalho naquela fonte. Identificar a raiz analisada, a data/revisão da análise e o que falta, distinguindo decisões, centralização e proteção. A cobertura se limita ao escopo examinado; analisar uma pasta não permite declarar o disco inteiro liberado. Arquivos fora do suporte, excluídos da análise ou com leitura incompleta devem impedir uma afirmação indevida de conclusão integral. O resumo complementa as condições por arquivo, sem autorizar esvaziar ou formatar o dispositivo.

**Gráficos — pedido de Caio em 20/11/2026:** após responder que a distinção entre proteção e pendências estava clara, sugeriu gráficos para ajudar. Proposta acrescentada ao exemplo: barra de volume do Plano (copiar/reutilizar), barra de capacidade do Drive (conferido/selecionado/livre/excesso) e barra de situação dos arquivos da fonte (proteção conferida, nuvem pendente, cópia pendente/falha, decisão pendente e versão dispensada). A composição específica ainda precisa de avaliação de Caio. Usar os mesmos dados das listas, com unidade e escopo explícitos e estados exclusivos. No roteiro, permitir alternar arquivos/MB e usar a legenda para filtrar a lista; o gráfico mantém o escopo completo e filtros não mudam escolhas ou operações. Versões dispensadas não entram na categoria protegida. Proporções por conteúdo único no plano/nuvem não devem ser confundidas com ocorrências e bytes da fonte nem com capturas. Não alegar espaço efetivamente liberado.

Proposta de apresentação: separar as ocorrências com condições atendidas, as versões dispensadas por decisão e os itens pendentes, com motivos. Cada linha identifica fonte, caminho, conteúdo, destino central, evidência remota e data da conferência. Acesso à pasta abre o contexto correto no Windows quando disponível. Fonte desconectada permanece identificável, mas não é apresentada como arquivo atualmente acessível.

O relatório exportado registra um retrato do plano e de suas evidências, incluindo identificação/versão e data de emissão. Uma mudança posterior de arquivo, fonte, decisão ou proteção pode exigir nova conferência; exportar não renova evidências. Não converter indicação de pasta em autorização para apagar todos os seus arquivos, pois pode haver itens pendentes, fora do suporte ou excluídos da análise.

Uma atualização posterior da fonte pode registrar a ausência dos arquivos. Ausência observada, ação manual declarada e integridade/proteção do conteúdo preservado são fatos distintos; a ausência não prova por si só que o arquivo foi excluído, nem que a cópia central/remota continua íntegra.

## Exportação para consulta independente

**Decisão confirmada:** fornecer exportação legível da organização além do backup restaurável do catálogo. Incluir origens, identidades dos conteúdos, relações/grupos, metadados consolidados com proveniência e decisões, com estados e datas de referência. Deve ser possível consultar isso sem executar o Lumina.

A proposta distingue originais acessíveis em pastas, snapshot restaurável do catálogo, exportação independente e roteiro de limpeza. Mostrar claramente qual resultado uma ação gera, seu escopo e revisão/data; uma exportação da organização não representa uma nova verificação de integridade. Oferecer geração consistente e especificar sua participação no fluxo de proteção. O formato aberto, a representação de grupos e os vínculos com nomes/caminhos serão detalhados na engenharia.

## Mídias com falhas e modos de operação

**Preservação com alerta — decisão confirmada:** se houver indícios de corrupção e os bytes forem integralmente legíveis, sugerir preservar o arquivo com diagnóstico explícito e procurar outra cópia saudável quando possível. A aprovação continua pelo plano; a exceção não entra como um caso simples sem problemas. Se a leitura dos bytes falhar, apresentar o impedimento real e manter pendente.

A interface deve separar “cópia dos bytes conferida”, “mídia validada” e “validação inconclusiva/limitada”. Falha de miniatura, falta de codec ou formato sem suporte não comprovam corrupção. Um original suspeito copiado com fidelidade permanece suspeito; não usar apenas o selo de proteção para sugerir que sua reprodução/saúde foi recuperada. O roteiro de limpeza deve continuar expondo a exceção, e eventual dispensa segue decisão própria.

**Desempenho — decisão confirmada:** permitir alternar entre modo discreto e intenso. Apresentar a diferença em termos de uso do computador e tempo de processamento, mantendo as mesmas exigências de integridade/aprovação. Propor controle comum no acompanhamento de atividade e na bandeja, indicando o modo atual. Ajustar consumo nos pontos seguros; a mudança de modo preserva filas, resultados concluídos e contexto de revisão.

## O que muda na interface atual

### Tags, identificação de equipamentos, vídeos e avaliações

Caio destacou que as tags eram uma boa ideia, mas precisam de melhorias; exemplificou pássaros, animais, drone, câmera, paisagem, astrofoto e lua. Pediu cuidado com normalização dos nomes de drones e com metadados de vídeos, que já eram um desafio. Esclareceu que todos os seus drones são DJI e que o problema relatado é ver códigos no lugar dos nomes comerciais, citando Mini 2 como exemplo e outro DJI sem nomear o modelo. Confirmou manter favoritos e retirar as estrelas do fluxo principal. As propostas técnicas abaixo não equivalem a funcionalidades já implementadas.

- **Tags:** `src/Gallery.tsx` já oferece busca/criação, seleção de várias tags, aplicação em lote e filtro; `src-tauri/src/tags.rs` registra associações e desfazer atômico e interpreta nomes com separadores de hierarquia. A leitura de `src-tauri/src/gallery.rs` confirma que o filtro por `tag_id` compara a associação exata e as opções contam associações diretas; isso ainda não atende à busca por descendentes confirmada por Caio. A busca textual por nome também não substitui a travessia da hierarquia. Reutilizar essa base e especificar organização/gestão, tratamento de nomes equivalentes, inclusão de descendentes e combinação de filtros. O suporte atual a separadores não comprova uma gestão completa de árvore. Manter campos técnicos estruturados separados de tags pessoais, sem obrigar o usuário a recriar equipamento/data/local como tags.
- **Nomes dos drones:** no caminho inicial de `engine.rs`, a câmera é obtida de `Model`; no enriquecimento de fotos em `metadata.rs`, pode resultar da combinação de `Make` e `Model`. Esses caminhos distintos precisam de uma política comum. Proposta: conservar fabricante/modelo observados com proveniência e usar identificação canônica/aliases para exibição e busca. Permitir corrigir a identificação no catálogo sem sobrescrever o original; nomes/códigos ambíguos continuam não identificados até haver evidência. A normalização não deve juntar modelos distintos ou identificar uma unidade física específica sem evidência.

  A referência primária do [módulo DJI do ExifTool](https://github.com/exiftool/exiftool/blob/master/lib/Image/ExifTool/DJI.pm), consultada em 17/11/2026, confirma suporte a famílias de metadados DJI, incluindo informações de imagens e protocolos de vídeos de alguns modelos. Isso não comprova uma tabela universal de equivalência entre o código de câmera observado e o nome comercial do drone, nem que a versão empacotada do Lumina cubra todos esses protocolos. Separar extração de campos e normalização de nomes; conferir as correspondências dos códigos efetivamente encontrados antes de exibir um modelo comercial. Nenhum código específico do acervo foi fornecido ou inspecionado nesta discussão.
- **Vídeos:** o inventário técnico em `engine.rs` já usa FFprobe para contêiner, codecs, taxa de quadros, bitrate e formato de pixels; o enriquecimento sob demanda de `metadata.rs` retorna os dados existentes para vídeos sem seguir o fluxo de extração adicional de fotos. Especificar como complementar e reconciliar as informações de ExifTool/FFprobe, incluindo datas e fuso quando disponíveis, duração, dimensões, rotação de exibição, áudio e equipamento. Distinguir desconhecido, não aplicável, conflito e falha de extração. Não usar bitrate, resolução ou uma taxa nominal isoladamente para declarar qualidade superior. Campos que não são solicitados pelo comando atual não devem ser apresentados como já cobertos por ele.
- **Avaliações — decisão confirmada:** manter favoritos e retirar as estrelas do fluxo principal. A interface atual usa estrelas de 1 a 5, aplicação em lote, atalhos e filtro por nota mínima; revisar esses pontos na implementação para não deixar ações de avaliação ocultas ou sem contexto na jornada principal. A escolha não exige excluir os campos/valores históricos do banco. Favorito é seleção pessoal e não representa confiança do comparador, versão preferida, integridade ou aprovação para descarte.

Leitura do código em 17/11/2026:

- `src/App.tsx`, função `Duplicates`: lista de grupos exatos, seleção em lote, filtros, detalhes sob demanda, ações por grupo/ocorrência e relatório de limpeza já existem. Reaproveitar a infraestrutura e os componentes úteis. Hoje “Protegidas” e “Elegíveis” usam o mesmo critério de filtro; a proposta exige nomes/estados que expressem diferenças reais.
- As ações “Manter todas” e “Marcar candidatas” são voltadas a ocorrências e limpeza. O fluxo inicial proposto precisa apresentar primeiro o que entra no acervo, deixando explícito o objeto de cada ação.
- `src/Gallery.tsx`, função `Comparison`: já há comparação lado a lado, diferenças técnicas e zoom sincronizado. A ação atual escolhe uma única vencedora e põe alternativas em revisão; adaptar para múltiplas versões preservadas e corrigir agrupamentos.
- Exibir uma primeira ocorrência como “Referência” não deve implicar que seja superior. Explicar origem de leitura sugerida e motivos, distinguindo-os de preferência editorial.

**Redesenho visual — decisão posterior confirmada:** Caio quer redesenhar também a identidade visual. Essa escolha substitui a premissa anterior de conservar a aparência inteira. Definir direção estética e aplicar tipografia, cores, espaçamento, ícones e estados de forma coerente às jornadas propostas. A base do visualizador, comparação, detalhes, seleção e componentes acessíveis continua reaproveitável, com adaptação de apresentação; preservar os requisitos de teclado, foco e contraste das correções anteriores. Os exemplos fictícios da conversa ajudam a discutir comportamento, mas não aprovam a nova identidade nem representam código incorporado ao aplicativo.

**Direção e referência — decisões confirmadas em 19/11/2026:** visual sóbrio e contemporâneo, cores discretas e destaque para as mídias. Seguir o tema do Windows por padrão, permitindo a escolha manual de claro/escuro. Lightroom e produtos Adobe são referências de experiência; Caio já sabe utilizar Lightroom, sem especificar a edição/versão. O uso dessa referência não inclui editor fotográfico, notas por estrelas ou outras capacidades fora do escopo definido.

### Direção visual inicial: Fontes, Revisão e Biblioteca

Preparada em `outputs/direcao-visual-lumina.html` para discussão na conversa, com dados e fotografias fictícios em relação ao acervo de Caio. Não foi incorporada ao aplicativo. Propõe uma navegação lateral estável e conteúdo central com detalhes contextuais; usa tema do ambiente e alternância local para avaliar claro/escuro. A documentação primária da Adobe sobre [organização no Lightroom](https://helpx.adobe.com/lightroom/desktop/organize-photos/organize-photos.html) e [navegação/comparação no Lightroom Classic](https://helpx.adobe.com/lightroom-classic/desktop/viewing-photos/browse-compare-photos.html), consultada em 19/11/2026, orienta padrões de grade, informação e comparação. Não foi confirmada preferência de Caio por uma dessas duas edições especificamente.

| Área | O desenho permite avaliar | Limite do exemplo |
| --- | --- | --- |
| Fontes | Origens conectadas, análise parcial, fonte ainda não analisada, pastas localizadas e destino físico. | Quatro fontes ilustrativas; não é o inventário dos 9 a 10 dispositivos relatados e não inicia busca real. |
| Revisão | Lista de grupos com detalhe ao lado; original/edição/redução, cópias exatas, burst com capa e fila separada de casos incertos. Adicionar escolhas ao plano mantém o grupo aberto; alterar escolhas retira sua inclusão anterior. | As relações, metadados e estados são fictícios. Não calcula hashes, qualidade ou equivalência e não executa cópia ou upload. |
| Biblioteca | Uma entrada por captura/conjunto apresentado, versão de capa trocável, versões preservadas, favoritos, tags manuais e filtro por categoria incluindo descendentes. Estados físico e remoto aparecem separados. | As cenas ilustram estados da jornada, sem uma transição real de centralização entre telas. A capa de burst não aplica organização a todas as capturas automaticamente. |

Os controles alteram apenas a proposta visual. O exemplo não cobre ainda aprovação/execução completas do plano, recuperação, conector Drive, comparação real de vídeos, geolocalização, gestão completa da árvore de tags, bandeja, energia ou notificações. As fotografias ilustrativas de [floresta](https://images.unsplash.com/photo-1441974231531-c6227db76b6e) e [pássaro](https://images.unsplash.com/photo-1444464666168-49d633b86797) foram obtidas do Unsplash e incorporadas localmente à proposta; seus nomes/atributos de captura exibidos são dados de exemplo, não metadados verificados dessas fotografias.

Conferência do desenho: navegação, escolhas e invalidação da inclusão no plano, permanência no grupo, capa de burst, filtro por descendentes após aplicação manual de tags, tratamento literal de texto, resultado vazio, tema do ambiente e ausência de transbordamento horizontal nas três áreas a 320 px. Foram inspecionadas capturas de revisão em escuro e de biblioteca/fontes em claro no Edge. Isso verifica o exemplo de interação, não os algoritmos, suporte de formatos ou requisitos do aplicativo real.

### Jornada integrada: revisão, plano e proteção

**Reavaliação do fluxo completo:** após os percursos guiados, Caio respondeu que ainda precisa se convencer do “way of work”. A [análise de reavaliação](2026-11-20-reavaliacao-fluxo.md) registra a dúvida sem convertê-la em aceite ou atribuir uma causa ainda não confirmada. O exemplo concentra casos especiais e a condução por controles não demonstra a redução de esforço em muitas fontes. Avaliar trabalho contínuo na fonte, plano sugerido e exceções, respeitando aprovação em lote e decisões globais já confirmadas. Não continuar a microavaliação como se o desenho completo estivesse fechado.

**Preocupação principal esclarecida:** Caio respondeu que não consegue enxergar o funcionamento com tantas fontes e arquivos. A próxima avaliação deve mostrar a [operação entre várias fontes](2026-11-20-operacao-multiplas-fontes.md): panorama de disponibilidade/cobertura/pendências, catálogo global e grupos compartilhados, decisões reaproveitadas e novidades incrementais. Entrada por fonte continua confirmada; não é um catálogo ou uma decisão independente a cada disco. Compreensão da escala não será inferida de outra avaliação de botão/capa.

Em 20/11/2026, a [jornada integrada para avaliação](2026-11-20-jornada-revisao-aprovacao.md) reúne as escolhas confirmadas em um exemplo interativo: entrada por fonte, lotes por motivo, versões com locais expansíveis, comparação sincronizada, correção de relações, histórico, resumo por fonte, aprovação e execução distintas, falha isolada, início separado de proteção e roteiro com pendências. Inclui Biblioteca coerente com os resultados ilustrativos e cota remota que diminui após o envio. O percurso, os limites e a conferência estão registrados no documento; não são novas decisões de Caio nem implementação do aplicativo.

**Entrega da apresentação:** Caio confirmou que recebeu apenas texto/comando/caminho no chat, sem a interface. Após a abertura do exemplo local no navegador, confirmou “abriu” e avaliou positivamente o primeiro grupo de revisão. Prosseguir pelo navegador, sem depender da referência de visualização no chat. A avaliação das etapas seguintes permanece aberta.

## Critérios para avaliar a UX durante a implementação

Antes de aprovar o desenho como pronto, verificar se a pessoa consegue:

1. Entender a diferença entre sete ocorrências, três versões e dois conteúdos escolhidos sem ler hashes/caminhos.
2. Entender o efeito de confirmar uma sugestão e distinguir isso de copiar ou excluir.
3. Preservar original e edição, corrigir falso agrupamento, adiar um grupo e desfazer uma decisão.
4. Revisar um lote sem examinar cada cópia idêntica; encontrar e ajustar exceções.
5. Interromper e retomar a revisão no mesmo contexto e entender o que mudou quando chegam novos itens.
6. Reconhecer fonte desconectada, evidência incompleta e proteção pendente sem perder a capacidade de decidir os demais itens.
7. Comparar duas versões de vídeo lado a lado, reproduzir/pausar e avançar em conjunto, reconhecendo limitações de reprodução ou sincronização.
8. Preservar original e edição, trocar a capa e descobrir um original superior depois sem confundir apresentação, preservação e retirada manual da versão antiga.
9. Acompanhar, pausar e retomar uma conferência periódica, distinguindo indisponibilidade de divergência comprovada e sem disparar envio de conteúdos novos.
10. Aplicar Pássaros em lote, encontrar as capturas pela categoria Animais e entender a relação sem aplicar manualmente todas as categorias ancestrais ou duplicar resultados por versão.
11. Reconectar um cartão reutilizado com novos arquivos de nomes repetidos, distinguindo a análise atual do histórico sem herdar indevidamente a conclusão anterior.
12. Consultar o resumo de uma fonte e identificar exatamente o escopo analisado, as pendências e as condições por arquivo, sem interpretar uma análise parcial como liberação do dispositivo inteiro.
13. Recuperar arquivos ou períodos escolhidos e entender a diferença para restauração completa de mídias/catálogo, com destino e conflitos explícitos. Escolher um backup anterior do catálogo, reconhecer a data e a compatibilidade e acompanhar a reconciliação com os arquivos atuais, sem interpretar evidências antigas como novas verificações nem iniciar trabalhos automaticamente.
14. Criar uma coleção por tag/período e ver novas capturas correspondentes aparecerem, sem alterar o conjunto de um lote aprovado anteriormente.
15. Entender quando uma tarefa está mantendo o computador acordado e confirmar que a solicitação termina ao pausar/concluir/sair, preservando a retomada após uma suspensão solicitada manualmente.
16. Receber avisos agrupados de conclusão/intervenção e abrir a etapa correspondente, sem repetição por arquivo nem execução implícita de uma próxima etapa.
17. Marcar um conteúdo como não incluído, encontrar cópia idêntica com outro nome em nova fonte e reconhecer a decisão anterior, sem perder a procedência; reconsiderar sem executar cópia/upload automaticamente.
18. Corrigir pontualmente uma data e distinguir valor observado/correção humana, mantendo o original intacto e sem movimentar arquivos gerenciados silenciosamente.
19. Comparar fotos lado a lado com zoom/movimento sincronizados e limites de prévia explícitos; distinguir três versões de vinte ocorrências sem perder acesso aos locais.
20. Revisar lotes separados por motivo na fonte escolhida, ajustar um grupo e deixar uma possível edição pendente sem incluí-la por aprovar outro lote.
21. Desfazer uma decisão recente e revisar uma antiga pelo histórico, entendendo efeitos em planos e mantendo visíveis as cópias já realizadas.
22. Recuperar conteúdo cujo nome conflita com arquivo diferente no destino, encontrar os dois e reconhecer o nome alternativo no resumo, sem novas cópias desnecessárias ao retomar.
23. Separar capturas agrupadas incorretamente na própria revisão, repetir a análise ou encontrar novas ocorrências em outra fonte e reconhecer a correção mantida; reconsiderá-la pelo histórico, com efeitos nos planos explícitos.
24. Vincular manualmente um original e sua edição à mesma captura, reconhecer a origem manual da relação e desfazer pelo histórico, sem confundir vínculo com igualdade binária, preservação ou execução; conflitos e efeitos posteriores ficam explícitos.

Usar tarefas representativas, teclado e dados controlados para conferir esses critérios. Isso faz parte da validação da entrega real, sem transformar a evolução em um piloto. O desenho ainda precisa da avaliação de Caio; o exemplo visual da conversa é fictício e não foi incorporado ao aplicativo.
