# Operação do acervo entre várias fontes

20/11/2026, America/Sao_Paulo. Caio esclareceu a principal dúvida sobre o fluxo: “Não consigo enxergar como isso vai funcionar com tantas fontes e arquivos”. Este documento apresenta o desenho para essa necessidade, sem registrar nova aprovação de telas, desempenho comprovado ou implementação no aplicativo.

## Um catálogo, várias entradas, acervo gerenciado separado

O ambiente informado tem 2 HDs, 3 discos internos e 4 ou 5 cartões: aproximadamente 9–10 dispositivos de origem. O primeiro destino é outro disco externo, separado, de 1 TB. Um dispositivo pode conter várias raízes analisadas; o Takeout extraído também é uma entrada lógica, não necessariamente outro dispositivo físico. Não presumir que dispositivo, pasta e sessão de análise são a mesma unidade.

O catálogo global fica no computador. Ele registra o inventário, as relações, decisões e trabalhos independentemente de já existir uma cópia no acervo. O disco do acervo guarda os conteúdos escolhidos; o Drive recebe a proteção em etapa iniciada por Caio. Analisar uma fonte não exige centralizar tudo que ela contém.

O catálogo distingue conteúdo, versão/captura e ocorrência. Vinte arquivos observados podem ser ocorrências de três versões de uma captura, e não vinte decisões independentes. Igualdade binária permite consolidar ocorrências; relação entre versões exige evidência/decisão própria. Cada origem continua rastreável.

## Visão global necessária

A proposta é começar por um panorama dos dispositivos e das pastas cadastradas, com:

- Disponibilidade: conectado, desconectado ou identidade a reconciliar.
- Escopo e cobertura: raízes escolhidas, última análise, partes concluídas, regiões com falha e o que nunca foi analisado.
- Resultados conhecidos: ocorrências, conteúdos conhecidos/novos e grupos que exigem decisão, sem confundir arquivos com capturas.
- Trabalho restante: escolhas, cópias, proteção e impedimentos que afetam aquela fonte.
- Atividade e retomada: etapa em andamento, pausa e motivo de espera, com resultados persistidos.

Esses são eixos distintos: uma fonte pode ter análise concluída, estar desconectada e ainda exigir cópia/proteção. Não comprimir tudo em um único selo “pronto”. Dados de fontes offline são observações históricas; consulta ao catálogo não renova verificações. Percentuais precisam de denominador e escopo conhecidos; cadastrar dez dispositivos não permite estimar a porcentagem de todos os arquivos do acervo.

Essa visão não estava representada de forma suficiente no exemplo de nove arquivos. Foi preparada uma apresentação específica, descrita abaixo, que ainda depende da avaliação de Caio antes de considerar a navegação aceita.

## Trabalho incremental, fonte por fonte

1. Caio escolhe a fonte que quer organizar/liberar. Para cartão conhecido reconectado, a análise aguarda “Atualizar análise”, conforme decisão já confirmada.
2. A análise atualiza observações do escopo e consulta o catálogo global. Conteúdos novos simples entram sugeridos no plano; cópias exatas conhecidas acrescentam ocorrências e reaproveitam decisões/evidências aplicáveis, sem nova escolha por caminho.
3. A revisão mostra os grupos que afetam essa fonte. Um grupo compartilhado com outros discos continua sendo o mesmo grupo, com seus locais expansíveis e histórico. Abrir outra fonte não duplica a decisão.
4. Relações sustentadas podem ser aprovadas em lote. Dúvidas, conflitos ou versões novas ficam distinguíveis; itens resolvidos continuam podendo avançar. Não transformar uma suspeita em dispensa automática.
5. O plano calcula conteúdos únicos a copiar/reutilizar, fontes de leitura disponíveis, destino e capacidade. A aprovação e a execução seguem as condições já definidas. Cópias idênticas válidas existentes não são criadas novamente.
6. Caio inicia a etapa separada do Drive. A evidência remota vale para o conteúdo efetivamente conferido e pode atender ocorrências de várias fontes. O relatório continua por ocorrência/escopo, com regras específicas para versões dispensadas.
7. Outra fonte entra no mesmo processo, acrescentando novidades e propostas de revisão. Os resultados válidos anteriores não precisam ser refeitos integralmente.

Não é necessário apresentar todas as fontes antes de avançar, conforme escolha de Caio. As fontes ainda não analisadas precisam continuar visíveis; uma conclusão sobre o inventário conhecido não prova exclusividade global. A cobertura necessária para uma limpeza manual é a do escopo e dos arquivos efetivamente tratados, com as demais condições de preservação/proteção.

## Exemplo de reaproveitamento entre fontes

Exemplo hipotético de uma captura; não são resultados do acervo de Caio:

| Entrada | O que aparece | Consequência no catálogo e na revisão |
| --- | --- | --- |
| Cartão A | A única versão conhecida de uma foto. | Registrar conteúdo/ocorrência e a decisão tomada com a evidência disponível. |
| HD 1 | Uma cópia binariamente idêntica. | Acrescentar o local à mesma versão e reaproveitar a decisão. Copiar/proteger apenas se ainda necessário; não pedir a mesma escolha pelo novo caminho. |
| Pasta do PC | Uma edição da mesma captura, após relação sustentada ou vínculo manual. | Acrescentar uma versão, preservar sua identidade e apresentar sua relevância para aprovação. |
| HD 2 | Uma versão comprovadamente superior à primeira, sem diferença editorial que justifique manter ambas. | Propor revisão daquele grupo, com ganhos e conflitos explicados; Caio aprova. Não revisar todo o HD anterior nem substituir silenciosamente arquivos. |

A chegada de uma versão nova não significa reabrir todas as decisões antigas. Atualizar o grupo e as dependências afetadas, preservando história, edições relevantes e capa explícita. Ao promover uma nova versão, conferir cópia/proteção e manter a retirada física anterior manual; a proposta não representa espaço já liberado.

## Desenho técnico para muitos arquivos

Reaproveitar SQLite e a infraestrutura atual, evoluindo o modelo para inventário global antes da centralização. Cópias exatas usam SHA-256 e busca indexada por conteúdo; nomes/caminhos iguais não provam igualdade. Relações visuais usam seleção indexada de candidatos, não uma comparação visual indiscriminada de cada arquivo com todos os demais. Selecionar candidatos não comprova equivalência ou qualidade.

ExifTool em lotes, FFprobe, FFmpeg, caches versionados e trabalhos duráveis continuam como base. Reutilizar análises válidas, processar o necessário e revalidar evidências para cada operação; tamanho/mtime sozinhos não renovam integridade. Persistir progresso por etapa/item e respeitar orçamento de I/O, memória e subprocessos. A leitura e o hash de uma fonte grande continuam podendo custar tempo.

A interface consulta páginas limitadas e resumos no banco; não mantém todas as mídias/ocorrências/miniaturas em memória. Virtualizar a grade sem limitar os dados acumulados é insuficiente. Índices e consultas reais precisam ser conferidos com planos de consulta; comparação e retomada precisam de testes de correção e escala durante a implementação. Este desenho não garante um prazo nem uma porcentagem de resolução automática.

Fontes desconectadas não precisam ser relidas para uma consulta ao histórico. Acesso visual, nova análise ou cópia exige uma localização apropriada disponível e revalidada; uma ocorrência alternativa precisa ter o conteúdo exato escolhido, não apenas ser uma foto parecida. Não exigir todos os discos conectados para qualquer decisão ou lote.

## O que precisa demonstrar para convencer sobre a rotina

- Uma entrada grande com casos simples produz plano em lote, sem seleção por arquivo.
- A mesma foto reaparece em várias fontes, mantendo uma decisão e todas as origens.
- Uma fonte nova altera só os grupos afetados, com propostas explícitas.
- Parte pode ser centralizada/protegida enquanto outras fontes ou grupos aguardam.
- Um cartão reutilizado gera novas observações, sem herdar a conclusão do conteúdo anterior.
- Panorama, detalhe da fonte, grupo global e roteiro permanecem coerentes nas contagens e nas condições apresentadas.

A quantidade real de arquivos, grupos complexos e tempo depende do inventário e da validação técnica. Não iniciar varredura pessoal para preencher essa lacuna sem que a tarefa a inclua. O próximo exemplo deve representar várias fontes e reaproveitamento de decisões, não somente mais operações sobre o cenário pequeno.

## Panorama preparado para avaliação

O novo exemplo está em `outputs/panorama-fontes-lumina.html`, com visualização local em `outputs/panorama-fontes-lumina-preview.html`. É uma demonstração da proposta de interação, sem implementação no aplicativo, leitura de discos, cálculo real de hashes, cópia de arquivos ou acesso ao Google. Os resultados preparados entram apenas quando se clica em analisar a fonte. Atualizar novamente a mesma fonte é idempotente; reconectar não inicia análise.

Há dez fontes cadastradas, com resultados fictícios disponíveis para quatro delas. As seis restantes conservam quantidade desconhecida. O destino de 1 TB aparece separado e seu espaço livre não é inventado. Os contadores globais não são percentuais do acervo real.

| Entrada, nesta ordem | Ocorrências da fonte | Conteúdos novos nessa entrada | Já conhecidos nessa entrada |
| --- | ---: | ---: | ---: |
| Cartão A | 1.000 | 1.000 | 0 |
| HD 1 | 10.000 | 9.499 | 501 |
| PC · disco 1 | 5.001 | 1 | 5.000 |
| HD 2 | 10.001 | 4.501 | 5.500 |
| Total | 26.002 | 15.001 | 11.001 |

Esses totais distinguem ocorrências e conteúdos binários; não representam número de capturas nem capacidade medida. As interseções são definidas por intervalos de identificadores preparados. A captura 650 começa com uma redução no cartão, reaparece idêntica no HD 1 e no PC, ganha uma edição no PC e um original superior no HD 2. As relações/atributos são fictícios, acompanhados por uma única imagem de referência; não demonstram reconhecimento visual nem superioridade real.

O panorama mantém lista de fontes, resumo global, filtro por fonte, lotes de conteúdos simples, grupo compartilhado com locais expansíveis, histórico e resumo do plano no mesmo contexto. Conteúdos simples entram sugeridos em lote; a amostra usa páginas de seis registros. A proposta do grupo precisa de aprovação e não muda a decisão anterior silenciosamente. Ao trocar a fonte, a decisão permanece global. Um lote de casos resolvidos pode ser aprovado e copiado na simulação enquanto o grupo aguarda.

A cópia simulada registra conteúdos únicos: depois dos 1.000 do cartão, o HD 1 reutiliza 501 e acrescenta apenas 9.499. A chegada do original não apaga a redução anteriormente copiada. O contador físico retém esse arquivo; não afirma que todos os arquivos físicos continuam selecionados logicamente para preservação. Drive permanece não iniciado e nenhuma fonte é declarada liberada para exclusão. O cenário exige a fonte escolhida disponível para simular sua cópia; seleção de local alternativo e execução durável ficam para o contrato real.

Verificação: `node outputs/check-panorama-fontes.mjs` passou. Foram conferidos aritmética independente, outra ordem de entrada, atualização sem duplicação, reutilização entre fontes, proposta sem substituição silenciosa, plano parcial, aprovação antes de cópia, preservação de resultados físicos, disponibilidade/histórico, persistência de 1.274 bytes, páginas limitadas, temas e ausência de overflow a 320 px. As telas clara, escura e estreita foram geradas e inspecionadas; foi ajustado o contraste dos avisos externos ao mudar apenas o tema do produto. Esses testes verificam o exemplo, sem medir velocidade do motor ou provar qualidade dos agrupamentos.

Avaliação pendente: se Caio consegue acompanhar o conjunto e entender o que precisará rever a cada nova fonte. A demonstração não prevê a proporção real de casos simples/complexos. Recuperação, reuso de cartões formatados, falhas reais, prévias e conferência remota continuam fora deste novo recorte; seus requisitos anteriores permanecem válidos.

## Retorno sobre os nomes dos estados

Caio avaliou o panorama como “parece bom” e pediu nomes mais intuitivos, possivelmente em pills. Isso é um retorno positivo sobre a direção, sem aprovação definitiva do fluxo inteiro. A apresentação passou a usar pills com texto: neutro para disponibilidade/etapas ainda não iniciadas, âmbar para intervenção, azul para sugestões/escolhas e verde para cópia física conferida. Cor não é o único sinal; a conclusão física também tem uma marca de conferência.

O detalhe mantém quatro campos distintos: Análise, Suas escolhas, Acervo físico e Google Drive. Os termos incluem “A analisar”, “Revisar sugestões”, “A copiar”, “Parte copiada”, “Cópia conferida” e “Enviar ao Drive”. A lista de fontes mostra disponibilidade e a próxima pendência principal, sem declarar o dispositivo inteiro pronto. Quando os itens escolhidos já estão copiados, a pendência principal é “Enviar ao Drive”, que não inicia envio nem implica proteção concluída. “Guardar”/“Não incluir no acervo” são escolhas sobre versões; não significam cópia executada ou exclusão autorizada. O roteiro de exclusão permanece pendente.

O estado persistido e os critérios de aprovação/cópia foram preservados. A alteração é da apresentação local, sem mudanças no aplicativo. A suíte existente do panorama foi ajustada aos textos e executada novamente; nenhuma medição real de desempenho foi acrescentada.

## 21/11 — descoberta das novas versões não foi intuitiva

Após não localizar “Nova versão encontrada”, Caio avaliou: “nao ficou bom, ta pouco intuitivo”. O aviso dependia de abrir o botão genérico “Captura 650” e ficava abaixo das miniaturas; após aprovação, sumia e dava lugar a “Escolha confirmada”. Pedir que procurasse o aviso não resolveu a descoberta da pendência. Esse retorno impede considerar aprovada a revisão apenas porque o panorama recebeu avaliação positiva anterior.

Foi reorganizada a apresentação: uma chamada no alto da fonte informa “1 foto precisa da sua escolha”, o motivo específico (“Nova edição encontrada” ou “Original melhor encontrado”), a foto e o botão “Comparar versões”. A chamada permanece visível mesmo com o lote sem conflito aberto. A lista também usa o motivo em vez do identificador interno. O botão abre o detalhe e leva a comparação à área visível, sem aprovar nada nem avançar automaticamente para outro grupo.

A comparação distingue “Já escolhida por você” de “Encontrada agora”. O resultado proposto informa quais arquivos guardar e, quando aplicável, qual redução não incluir na nova centralização. Ações concretas incluem “Guardar a edição também”, “Usar o original e manter edições” e “Decidir depois”. Adiar mantém a pendência e permite consultar os itens resolvidos. Confirmar mantém a chamada como “Edição aprovada” ou “Original aprovado”, com a escolha acessível por “Ver escolha”; cópia, proteção e arquivos físicos não são alterados pela decisão. O resumo conta uma foto com suas versões, evitando apresentá-las como decisões independentes. Se a nova versão aguarda escolha, o botão de cópia explica “Revisar antes de copiar”, em vez de afirmar que não há cópia necessária.

Foi preparado `outputs/revisao-nova-versao-lumina-preview.html`, derivado do panorama por `outputs/preparar-revisao-nova-versao.py`. Abre diretamente a chegada da edição no PC: cartão/HD já conhecidos, versão anterior escolhida e cópias físicas simuladas preservadas. A chave de persistência dessa apresentação é separada da do panorama principal; abrir/reiniciar o exemplo focado não zera as escolhas da outra apresentação. A imagem é referência repetida, não prova visual de diferenças nem resultado do motor real. Tudo continua fictício e sem acesso a discos/contas.

A suíte existente passou também pelos caminhos de descoberta com lote simples aberto, comparação anterior/nova, adiamento sem confirmação, confirmação persistente, original posterior e isolamento entre as apresentações. Permanecem cobertos inventário/contagens, cópias únicas, temas e 320 px. A nova interação ainda precisa ser avaliada por Caio; não constitui aprovação do fluxo ou implementação no aplicativo.
