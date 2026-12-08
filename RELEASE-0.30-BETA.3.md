# Lumina 0.30.0-beta.3

Candidata de testes para Windows x64 com a recuperação do fluxo de trabalho e da apresentação visual. O aceite de UX depende do uso pelo usuário; os testes técnicos não substituem esse aceite.

## O que mudou

- Navegação fixa entre Biblioteca, Fontes, Atividade e Proteção. Configurações ficam em um painel próprio.
- Biblioteca com as capturas encontradas nas fontes, mesmo antes da preservação e da cópia. Filtros distinguem todas, com cópia no acervo, somente nas fontes e com escolhas pendentes.
- Busca, seleção e posição de rolagem preservadas ao alternar entre as áreas. Grade/lista, tamanho das fotos e agrupamento por mês dos resultados da página.
- Visualizador em janela dedicada, com navegação entre fotos e fechamento por Escape.
- Adicionar fotos reúne escolher a pasta, dar um nome e iniciar a análise. A fonte abre pelas fotos e pelas escolhas, com o inventário técnico em detalhes.
- Capturas simples recebem uma seleção sugerida. A conferência e a aprovação explícita registram as escolhas; a cópia tem um plano e uma aprovação separados. Versões incertas continuam na revisão manual.
- Atividade mostra análises e planos reais, com acesso ao plano correspondente. Após a cópia, há um caminho direto para a Biblioteca.
- Proteção abre pelo backup do catálogo; recursos avançados ficam em seções expansíveis.
- Paleta neutra com branco, cinza, grafite e azul discreto, nos temas claro e escuro. Mais espaço para fotografias, inclusive na janela mínima.

## Instalação

Baixe `Lumina_0.30.0-3_x64-setup.exe` na [release v0.30.0-beta.3](https://github.com/caiosegovia/lumina/releases/tag/v0.30.0-beta.3). A versão Windows aparece como `0.30.0-3`; a versão do produto é `0.30.0-beta.3`.

Para um teste com perfil separado, extraia o ZIP completo e abra `Iniciar-teste.cmd`. O perfil fica em `%LOCALAPPDATA%\LuminaBetaTests\0.30.0-beta.3`. O MSI é uma alternativa de instalação e pode exigir administração. Os executáveis ainda não têm assinatura Authenticode e dependem do WebView2.

## Limites

- Não há migração automática da biblioteca anterior; ela continua acessível pelo menu. As fontes do catálogo global existente são reutilizadas.
- A análise registra arquivos; a aprovação de escolhas não inicia cópias. O plano reúne as versões preservadas da fonte, incluindo escolhas anteriores, e precisa ser conferido.
- A indicação de cópia no acervo é o registro da cópia verificada, não uma nova verificação de disponibilidade ou integridade do disco neste instante.
- Backup do catálogo não inclui os arquivos de fotos e vídeos. Google real, acervo completo e uso prolongado continuam exigindo validação específica.

Veja o [roteiro e os resultados de validação](VALIDATION-0.30-BETA.3.md).
