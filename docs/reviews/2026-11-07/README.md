# Lumina — avaliação e proposta para aprovação

Revisão de 07/11/2026, horário de São Paulo. **Registro histórico anterior à implementação.** Na elaboração desta avaliação não havia mudanças na aplicação. Após a autorização de Caio para as fases 0 e 1, as correções e os resultados passaram a ser registrados em [entrega das fases 0 e 1](../../PHASE-0-1-DELIVERY.md). Os desenhos desta pasta continuam propostas para a jornada futura.

## Parecer

O Lumina tem uma base técnica útil para consolidar um acervo pessoal: cópia verificada, catálogo SQLite, deduplicação exata, preservação das fontes, fila persistente e visualizador limitado. A proposta merece continuidade. O principal problema é o percurso do usuário: o aplicativo organiza suas funções por áreas técnicas e importações individuais, enquanto Caio precisa primeiro descobrir o que existe em todas as fontes, entender versões e só então decidir o que centralizar.

Recomendo evoluir a base existente, com uma jornada **mapear → comparar → planejar → copiar e conferir → proteger**, em vez de iniciar por mais gráficos ou funcionalidades de descoberta.

## Referência correta

| Referência | Situação encontrada |
| --- | --- |
| `origin/main`, `1ee5809eadb760415bbf70172e54afb6ffb6b3d1` | Versão 0.24.2-beta.1; branch padrão atrasada |
| `v0.30.0-beta.1`, `929801f9e1ae7b0fe76a3ec43b40b6b7b5cf12b1` | Última publicação por data, em 04/10/2026; **base desta proposta** |
| Checkout local | `review/ultima-publicada`, criada a partir da tag, sem alterações no código |

O endpoint GitHub `/releases/latest` devolve uma publicação antiga porque as posteriores são pré-lançamentos. A conferência foi feita também pela lista de releases e tags. Publicação de referência: [Lumina 0.30.0-beta.1](https://github.com/caiosegovia/lumina/releases/tag/v0.30.0-beta.1).

As evidências da primeira leitura da branch padrão estão em `evidence-main-0.24/`. Não devem ser usadas para atribuir à 0.30 defeitos já corrigidos, como a ignorância das decisões no plano de limpeza ou o overflow antigo da galeria.

## Entregáveis

1. [Avaliação do produto, regras e implementação](01-avaliacao.md): arquitetura, aderência ao seu caso, regras existentes, lacunas e achados com referências.
2. [Review do frontend](02-review-frontend.md): nove seções, acessibilidade, estados, desempenho, consistência e verificações executadas.
3. [Proposta e plano de execução](03-proposta-plano.md): jornada, regras propostas, Google Fotos, prioridades, tarefas, dependências, critérios de aceite e estimativas.
4. [Desenho do fluxo e arquitetura proposta](04-fluxo.svg).
5. [Wireframe explicativo do mapeamento](05-wireframe.svg): desenho estático, com dados ilustrativos; não é uma tela desenvolvida.
6. [Registro de validação](06-validacao.md) e [evidência do navegador](evidence/browser-review.json).

## Decisões recebidas

- Uso pessoal no Windows; prioridade em confiabilidade e facilidade de uso.
- Aproximadamente 1 TB sem duplicatas; quantidade de arquivos ainda desconhecida.
- Fotos e vídeos de celular, câmera, drone, óculos Meta, cartões, HDs e Google Fotos. Áudio avulso considerado fora do escopo; o áudio dos vídeos permanece.
- Apenas um disco disponível atualmente. Mapear não deve exigir uma réplica; cópia no mesmo disco precisa ser identificada como tal.
- Mapear todas as fontes antes de decidir o que copiar.
- Pastas físicas por ano/mês, preservando nomes quando possível.
- Sugerir a melhor versão, sempre com confirmação humana.
- Destino dos arquivos nas fontes decidido conforme a fonte; isso não autoriza exclusão nesta etapa.
- Comparar Takeout e conexão com Google Fotos.

## Aprovação original e execução

As fases **0 e 1** foram autorizadas por Caio: fechar o contrato de estados e segurança e tornar consistente o fluxo existente. A entrega e a homologação pendente estão no documento vinculado acima. As fases 2 a 5 ficam planejadas para aprovação posterior. Remoção de arquivos nas fontes, integração de conta Google, reconhecimento de pessoas e distribuição de instaladores não foram incluídos nesta execução.
