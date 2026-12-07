# Contrato aprovado — fases 0 e 1

Autorização: Caio, em 07/11/2026. Base: `v0.30.0-beta.1`, SHA `929801f9e1ae7b0fe76a3ec43b40b6b7b5cf12b1`; implementação em `fix/fases-0-1`. A branch main permanece preservada. Uma futura integração deve levar esta linha de release e as correções juntas, sem reescrever main ou publicar automaticamente.

## Decisões de produto

Uso pessoal no Windows; fotos e vídeos, aproximadamente 1 TB. Fontes de câmera, drone, Meta/celular, cartões, HDs e Google Fotos. Áudio avulso fora do escopo. A jornada futura começa pelo inventário de todas as fontes; layout central por ano/mês, nomes preservados, preferência de versão confirmada pelo usuário. Destino dos arquivos nas fontes é decidido por fonte. Um único disco não comprova proteção independente.

Mapear todas as fontes e tornar a réplica opcional pertencem à fase 2. Relações de versões, Takeout, conexão Google, remoção de arquivos, reconhecimento de pessoas e publicação de instaladores ficam fora desta implementação.

## Referência e integração futura

No checkout de 07/11, `origin/main` é ancestral da publicação: zero commits exclusivos em main e 14 commits na linha da tag. O merge-base é `1ee5809eadb760415bbf70172e54afb6ffb6b3d1`. A branch de implementação parte da tag, evitando reconstruir funcionalidades já publicadas sobre a main antiga.

Roteiro de integração: registrar as correções e documentos nesta branch; atualizar as referências remotas; comparar novamente a ancestralidade; abrir um PR para main que inclua os 14 commits da linha publicada e os patches; executar o CI Windows e revisar o diff completo. Caso main avance, resolver conflitos numa branch de integração e repetir os gates antes do merge. Não fazer cherry-pick isolado dos patches sobre a 0.24. A execução local destas fases não realizou commit, push, merge ou release.

## Capacidades e resultado de cada etapa

| Estado do trabalho | Evidência disponível | Ação e resultado esperado |
| --- | --- | --- |
| `queued` | Solicitação persistida | Aguardar ou cancelar; não dizer que já copiou |
| `analyzing` | Inventário/validação em andamento | Pausar/cancelar; resultado pronto permite revisão |
| `ready` | Análise concluída, sem importação autorizada | Revisar seleção e espaço antes de copiar |
| `consolidating` | Cópia e conferência em andamento | Pausar/cancelar; somente cópia verificada é promovida |
| `batch_pending` / `waiting_space` | Resultado do lote ou impedimento de espaço | Abrir revisão, ajustar seleção/espaço e continuar |
| `protection_pending` / `waiting_backup_space` | Acervo copiado; réplica pendente | Resolver destino/espaço e iniciar a proteção |
| `protecting` | Cópia de proteção ou verificação em execução | Identificar qual operação está ativa; pausar/cancelar |
| `paused` / `pausing` / `canceling` | Controle solicitado ou aplicado | Mostrar transição; não anunciar término antes da confirmação |
| `failed` / `backup_error` | Falha e etapa persistidas | Conferir motivo; repetir etapa compatível. Verificação/proteção/sincronização retomam sua fila própria |
| `interrupted` | Trabalho recuperável após encerramento | Retomar sem reiniciar uma importação como outra operação |
| `completed` / `canceled` | Resultado da operação identificada | Mostrar histórico; concluído não comprova proteção independente |
| Estado não reconhecido | Contrato incompleto | Exigir atenção; não classificar como sucesso |

## Leitura dos desenhos com os casos de Caio

O [fluxo](reviews/2026-11-07/04-fluxo.svg) e o [mapa de fontes](reviews/2026-11-07/05-wireframe.svg) continuam sendo desenhos da jornada futura. A [entrega das fases 0 e 1](PHASE-0-1-DELIVERY.md) distingue essa proposta do aplicativo já corrigido.

- Cartão e HD desconectados: o mapa futuro mantém a última observação e avisa que a conferência está pendente. Nesta fase, uma falha ao ler a fonte interrompe a análise e não confirma ausências.
- Foto idêntica no celular e no cartão: a deduplicação exata existente mantém as ocorrências. Uma edição ou recompressão não recebe decisão automática de melhor versão; essa jornada é da fase 3.
- Apenas um disco: duas pastas não demonstram proteção física independente. O setup sem réplica e a entrada pelo mapa são da fase 2; esta entrega corrige a mensagem e a evidência do fluxo atual.

A autorização recebida permite executar estas fases. A revisão visual pessoal dos desenhos e a homologação com mídias dos dispositivos continuam como passos de validação com Caio; não foram substituídas por testes sintéticos.

## Vocabulário e evidência

| Conceito | Significado | Próxima ação |
| --- | --- | --- |
| Análise | Leitura da fonte; não copia nem remove mídia | Revisar o resultado antes da cópia |
| Análise incompleta | Uma pasta/arquivo não pôde ser lido | Reconectar/corrigir acesso e repetir; não concluir ausência |
| Cópia no acervo | Arquivo promovido após SHA-256 válido | Conferir pendências; configurar/executar réplica |
| Réplica verificada | Conteúdo da cópia confere com o hash do catálogo na data registrada | Não presumir upload ou disco independente |
| Saúde desconhecida | Consulta não concluída ou falhou | Tentar novamente; nunca mostrar saudável por omissão |
| Na fila / executando | Trabalho supervisionado, etapa e progresso próprios | Acompanhar, pausar ou cancelar conforme capacidade |
| Aguardando decisão / unidade / espaço | Trabalho depende de condição explícita | Mostrar a ação que destrava |
| Concluído | A operação identificada terminou, com seu resultado | Não significar automaticamente que todas as etapas acabaram |
| Preferência / manter / revisar | Decisão no catálogo | Não autoriza remoção de originais |

O fechamento de um painel encerra seu observador, não o trabalho durável. Uma ação de múltiplas tags é uma transação e um desfazer. Correção de captura preserva hora de calendário e explicita offset opcional, sem adotar silenciosamente o fuso do computador.

## Gates desta entrega

- Destino de migração validado e bloqueado antes da cópia; réplica/outra biblioteca não são destinos válidos. Interrupção preserva mestre antigo e permite retomar a reserva própria.
- Falha → revalidação da réplica restaura estados coerentes atomicamente.
- Erro de enumeração nunca vira ausência confirmada; abordagem conservadora sem novo schema de inventário nesta fase.
- Startup/dashboard recuperam erro; saúde vem de consulta real; controles de diálogo têm foco, Escape e retorno ao acionador.
- Contraste corrigido nos tokens; geometria, busca, visualizador e jornadas existentes preservados.
- Dependências corrigidas dentro das versões compatíveis, testes frontend/Rust, build, fmt, Clippy e smoke visuais.

## Amostragem para homologação

Automação usa somente fixtures sintéticos e amostras redistribuíveis já existentes. Homologação pessoal futura: RAW+JPEG, HEIC, vídeo do drone/Meta/celular, captura sem offset, captura perto da meia-noite e em viagem, nomes repetidos, pasta inacessível, unidade offline, falta de espaço e interrupção. Não publicar dados de Caio. Os benchmarks ignorados e a escala real de 1 TB exigem uma sessão própria; build verde não os substitui.
