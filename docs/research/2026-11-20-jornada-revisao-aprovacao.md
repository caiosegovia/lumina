# Jornada de revisão, aprovação e proteção

20/11/2026, America/Sao_Paulo. Proposta interativa para avaliação de Caio, a partir do [plano consolidado](2026-11-19-plano-consolidado.md) e das [decisões de UX](2026-11-17-ux-decisoes.md). Não registra aceite integral, implementação no aplicativo ou execução sobre mídias reais.

## Exemplo apresentado

O exemplo de conversa em `outputs/jornada-lumina.html` reúne Fontes, Revisão, Plano, Biblioteca, Proteção e o roteiro da fonte. Histórico é acessível globalmente. O atalho para o roteiro na navegação serve à avaliação desta jornada; não define uma sexta área obrigatória para a arquitetura final.

Estado da avaliação após a condução: Caio ainda não está convencido de que essa seja a melhor rotina de trabalho. A [reavaliação do fluxo](2026-11-20-reavaliacao-fluxo.md) passa a orientar a discussão do conjunto; esta demonstração continua sendo material exploratório, sem aprovação integral. A próxima discussão deve esclarecer o atrito e demonstrar escala/reaproveitamento de decisões, em vez de apenas percorrer outro controle.

Fotografias são referências reutilizadas do exemplo visual anterior; dados, formatos atribuídos, relações, fontes, diagnósticos e capacidades são fictícios. A mesma fotografia ilustra diferentes versões/capturas. Não há evidência real de edição, burst, igualdade binária ou falha obtida dessas referências.

Uma fonte contém nove arquivos, somando 90 MB:

| Caso | Arquivos nesta fonte | Resultado proposto |
| --- | --- | --- |
| Original, edição e redução | 24 + 12 + 2 MB | Preservar original e edição; redução dispensada somente por decisão explícita. |
| Conteúdo já centralizado, com três ocorrências conhecidas | 10 MB | Reutilizar a cópia física; proteção remota ainda pendente. |
| Duas capturas agrupadas incorretamente | 9 + 9 MB | Fila incerta; permitir separar e, pela ação explicitamente rotulada, preservar ambas. |
| Burst | Três capturas de 8 MB | Preservar todas, com escolha de capa. |

Ao confirmar os casos acima: oito conteúdos preservados, 88 MB; 10 MB já centralizados e 78 MB de cópias novas. A redução continua existindo na fonte. As ocorrências em outras fontes não multiplicam os bytes de cópia do plano.

## Percurso para avaliação

1. Abrir a revisão pela fonte e consultar os lotes por motivo; abrir detalhes não adiciona grupos ao plano.
2. Comparar original e edição com zoom e movimento sincronizados. Inspecionar os locais expansíveis sem repetir uma miniatura para cada cópia idêntica.
3. Confirmar versões e burst; manter o grupo aberto. Deixar o caso incerto pendente ou corrigir a relação. Separar/vincular original e edição demonstra a correção manual; o vínculo não decide a preservação.
4. Conferir o resumo por fonte e os destinos; aprovar uma revisão concreta e iniciar a cópia separadamente.
5. Acompanhar cópia, pausa e retomada. Se o caso corrigido estiver incluído, uma falha isolada simulada afeta a captura B e permite continuar os itens independentes; tentar novamente conclui esse item no cenário.
6. Iniciar a proteção em outra etapa. A cota fictícia começa com 60 MB disponíveis; a sugestão seleciona 46 MB quando original, edição e conteúdo já existente estão centralizados. Valores enviados reduzem o espaço restante; seleção excedente bloqueia o início.
7. Consultar Biblioteca e roteiro. Centralização não implica proteção remota; a redução dispensada não é descrita como possuindo backup idêntico. O resumo não declara toda a fonte liberada nem espaço efetivamente excluído.
8. Consultar o histórico e reconsiderar uma decisão, preservando resultados físicos/remotos. A confirmação informa que ajustes posteriores nos mesmos campos podem ser substituídos; escolhas em outros campos permanecem.

## Retorno durante a condução em texto

Caio considerou claro o exemplo de preservar original de 24 MB e edição de 12 MB, dispensando a redução redundante de 2 MB, com a condição de ficar visualmente intuitivo. Esse retorno corresponde à explicação textual da lógica; não registra aceite visual, demonstração efetivamente acessada ou aprovação integral da jornada. Continuar avaliando se as versões, escolhas, motivos e resultado são reconhecíveis nas telas.

Caio esclareceu em seguida que a demonstração no chat apareceu apenas como texto/comando/caminho, sem interface interativa. A dificuldade relatada era de apresentação; não interpretar como avaliação negativa ou aceite do desenho. Foi aberta a versão local de pré-visualização `outputs/jornada-lumina-preview.html` no navegador, e Caio confirmou “abriu”. Prosseguir por esse meio, sem depender da referência de visualização no chat.

Após a orientação para revisar “Original e edição”, manter original/edição selecionados e adicionar as escolhas ao plano, Caio respondeu “ficou bom”. Registrar avaliação visual positiva desse primeiro grupo. Não inferir uso de todos os controles opcionais, conclusão de tarefas não relatadas ou aprovação do plano/execução/proteção. A próxima etapa da condução é o resumo do plano por fonte.

Na etapa do plano, Caio relatou que aprovou e o botão da cópia permaneceu desabilitado; confirmou que o resumo mostrava 0 MB a copiar. Isso explica o bloqueio por ausência de cópias novas no conjunto selecionado, mas a tela não comunicava o motivo. Não inferir quais versões ele havia incluído ou copiado. Corrigida a apresentação do exemplo para explicar cada bloqueio: nenhuma escolha, nenhum conteúdo novo, revisão sem aprovação ou tarefa em andamento. Quando todos os conteúdos escolhidos já estão centralizados, o botão informa “Nenhuma cópia necessária”, com orientação visível para revisar outros itens ou preparar proteção. Aprovar não cria operações redundantes.

O teste específico `outputs/check-aprovacao-jornada.mjs` reproduz os dois caminhos em contextos novos: apenas o conteúdo já existente mantém a cópia desabilitada com motivo; confirmar original/edição apresenta 36 MB em dois conteúdos novos e habilita a cópia após aprovar. Ambos mantêm aprovação e estado do botão ao recarregar a página. Isso não reconstrói o estado exato do navegador de Caio; valida a regra e a correção da comunicação.

## Gráficos propostos após a avaliação

Caio confirmou que ficou claro distinguir o que está protegido e o que ainda impede a limpeza e sugeriu gráficos. Isso motiva a ampliação do exemplo, sem significar aprovação das composições abaixo.

| Tela | Gráfico acrescentado | Interpretação |
| --- | --- | --- |
| Plano | Barra de volume único escolhido, separando copiar e já centralizado. | Quantidade de bytes da operação, sem repetir ocorrências em outras fontes nem inferir economia efetiva. |
| Proteção | Barra do orçamento fictício inicial de 60 MB, distinguindo já conferido, seleção, livre após seleção e excesso. | A seleção não é upload realizado. O excesso aparece listrado, com limite explícito e operação bloqueada; não autoriza envio parcial de um arquivo. |
| Roteiro | Barra dos estados exclusivos de todos os arquivos analisados na fonte. | Alternância entre arquivos e MB; legenda filtra somente a lista, mantendo o denominador do gráfico. Versões dispensadas são separadas das protegidas. |

As barras acompanham os estados existentes, inclusive cópia com falha, repetição de envio e escolhas reconsideradas. Cores têm mapeamento estável e rótulos/valores visíveis; verde corresponde à proteção com evidências conferidas nos gráficos de proteção e roteiro. A barra física do plano não atesta proteção remota. Não há dependência de rede para os gráficos.

O exemplo tem nove ocorrências de arquivos na fonte, totalizando 90 MB. O plano padrão completo preserva oito conteúdos únicos/88 MB; são denominadores diferentes. Após proteger original, edição e o conteúdo já existente, o roteiro mostra três arquivos/46 MB protegidos, cinco arquivos/42 MB aguardando nuvem e uma redução/2 MB dispensada. Essa redução não é apresentada como cópia protegida. O usuário pode filtrar uma categoria sem alterar as decisões, a aprovação, os arquivos centralizados ou os resultados remotos.

A cota de 60 MB é somente o orçamento inicial fictício da demonstração. No produto, a capacidade depende da cota efetiva compartilhada da conta, incluindo usos de outros serviços/arquivos, conforme o plano consolidado; estes gráficos não dispensam essa consulta.

## Correção da apresentação da capa do burst

Caio relatou que só via o ponto de seleção e não compreendeu a questão da capa. O ponto era funcional, mas insuficiente para comunicar o efeito da escolha. O exemplo foi alterado para:

- Permitir escolher a capa clicando na miniatura inteira, com borda de destaque, rótulo “Capa do burst” e texto “Usada como capa” na captura escolhida; outras capturas mostram “Usar como capa”.
- Exibir separadamente “Proposta: preservar as 3 capturas” ou “No plano: preservar as 3 capturas”, além da indicação por arquivo. Após a inclusão, a ação informa que o burst completo já está no plano.
- Mostrar uma prévia de uma entrada agrupada na Biblioteca, com três fotos e o nome do arquivo que a representa; esse nome acompanha a escolha da capa.
- Identificar na Biblioteca a capa realmente exibida e o número de capturas centralizadas. Se a capa escolhida ainda não estiver centralizada, explicitar essa pendência em vez de apresentá-la silenciosamente como disponível.
- Manter o controle nativo de escolha única, navegação por setas e foco após a renderização. A troca de capa não adiciona/remove capturas, não invalida a aprovação do plano e pode ser revista pelo histórico.

A mesma fotografia representa as três capturas fictícias. Essa limitação está na legenda externa da demonstração; não há três fotos de sequência reais nesse material. A clareza da apresentação corrigida ainda depende da avaliação de Caio.

## Limites e propostas ainda sujeitos à avaliação

- Cópias, conferências, uploads, falha, capacidade e caminhos são mudanças locais no estado ilustrativo; não usam o motor Rust, discos nem Google Drive.
- Não cobre recuperação seletiva/completa, restauração de catálogo, reprodução de vídeos, substituição por original superior nem a experiência completa de gestão de tags/geolocalização. Esses requisitos permanecem no plano.
- Previews não permitem concluir qualidade dos originais nem demonstram alinhamento automático entre recortes. O conteúdo não serve para medir acurácia do comparador.
- A memória de interação da conversa não é o catálogo do aplicativo. O limite ilustrativo de 12 entradas no histórico não define retenção do produto.
- Uma tarefa ilustrativa restaurada da memória fica pausada; decisões que alterem preservação invalidam a aprovação do plano. Mudar apenas a capa mantém preservação e aprovação.
- Se a seleção de um envio pausado mudar, o lote incompleto deixa de ser retomado com a seleção antiga; o próximo início usa a seleção atual e mantém os resultados conferidos.
- Renomear, excluir, abrir pasta, exportar relatório e conectar contas não são operações reais desse exemplo.

## Conferência do exemplo

O roteiro automatizado em `outputs/check-jornada-lumina.mjs` confere navegação, consulta sem seleção implícita, zoom/movimento sincronizados, separar/vincular, histórico por decisão, escolha de capa independente da aprovação, resumo de bytes, aprovação antes da cópia, pausa/retomada, falha isolada e nova tentativa, ausência de upload automático, cota cumulativa, Biblioteca e roteiro. Confere também alternância de tema e transbordamento horizontal nas sete vistas e quatro grupos a 320 px.

A ampliação com gráficos confere as partições e totais em arquivos/MB, proporções de cada segmento, estados antes/depois da cópia e da falha, cota com e sem excesso e invariância das decisões ao filtrar/trocar unidade. Exemplo verificado: 46 MB protegidos + 42 MB aguardando nuvem + 2 MB dispensados = 90 MB da fonte; 46 MB já enviados + 16 MB selecionados excedem o orçamento de 60 MB em 2 MB, mantendo o envio bloqueado. A soma de dados é exata; a conferência geométrica tolera somente o arredondamento decimal da serialização CSS. O teste específico de aprovação e recarga também passou após a inclusão dos gráficos.

Foram inspecionados os novos gráficos do Plano e da Proteção em escuro e do Roteiro em claro. Quantidades, legendas, excesso listrado e limite da cota aparecem sem substituir a lista detalhada. Essa inspeção e os testes do exemplo não constituem avaliação de Caio nem validação do motor real.

A correção da capa acrescenta verificações de escolha pela miniatura, destaque/rótulo de uma única capa, atualização da prévia, navegação nativa por setas com foco mantido e preservação de três capturas após a escolha. O roteiro também confere que a capa chega à Biblioteca, as três capturas continuam listadas e a aprovação do plano permanece válida ao trocar só a capa. As verificações da jornada, gráficos, aprovação/recarga e largura de 320 px passaram após a correção.

Capturas do plano em escuro, roteiro em claro e revisão estreita foram inspecionadas; a revisão detectou e corrigiu herança de cor de texto no tema escuro. Isso verifica a interface ilustrativa, não integridade ou desempenho do aplicativo real. O desenho completo continua sujeito à avaliação de Caio.
