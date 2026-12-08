# Validação — Lumina 0.30.0-beta.3

## Roteiro para testar a experiência

Use uma pasta de amostra com fotos e vídeos, uma cópia idêntica de uma foto e, se possível, versões editadas da mesma fotografia. Escolha uma segunda pasta vazia para o acervo de teste.

1. **Abrir e configurar.** Instale a beta.3, ou extraia o ZIP completo e abra `Iniciar-teste.cmd` para usar um perfil separado. Em Configurações, confira a versão. Experimente os temas claro e escuro e reduza a janela. A navegação deve continuar disponível e as primeiras fotos devem aparecer sem atravessar painéis administrativos.
2. **Adicionar uma fonte.** Clique em Adicionar fotos, selecione a pasta de amostra, dê um nome e clique em Analisar pasta. Espere a conclusão. Confira miniaturas e nomes. Nenhuma cópia deve começar nesta etapa.
3. **Explorar antes da cópia.** Abra Biblioteca. As capturas analisadas devem aparecer mesmo sem um destino cadastrado. Experimente a busca por nome, grade/lista e tamanho das fotos. Busque algo, vá a Fontes e volte: busca, resultados e seleção devem continuar. Abra uma foto e feche com Escape.
4. **Organizar.** Abra os filtros e as coleções. Confira favoritos, tags e coleções com uma amostra pequena. Campos de data, câmera e localização dependem dos metadados dos arquivos. Lugares do acervo mantém o escopo de arquivos centralizados.
5. **Conferir escolhas.** Abra a fonte. Desmarque uma captura simples, clique em Conferir escolhas e confira a lista. Volte sem aprovar uma vez; depois aprove apenas o conjunto desejado. A captura desmarcada deve continuar pendente. Nenhum arquivo deve ser copiado nessa aprovação.
6. **Revisar versões.** Em Revisar versões, abra uma captura que tenha variantes. Confira a comparação e os efeitos de preservar ou excluir uma versão das escolhas. Versões incertas não devem ser aprovadas pelo atalho de escolhas simples. A decisão não exclui o arquivo original da fonte.
7. **Configurar o destino.** Vá a Destino e cópia, cadastre o disco/pasta exclusiva para o teste e prepare o plano. Confira contagem, tamanho, destinos e escolhas pendentes. O plano pode incluir escolhas preservadas anteriormente nessa mesma fonte.
8. **Copiar.** Confirme o resumo e aprove o plano. Aguarde a conclusão e abra Ver na Biblioteca. O filtro Com cópia no acervo deve mostrar as capturas copiadas; as pendentes permanecem disponíveis em Todas. Confira os arquivos no destino e a preservação dos originais.
9. **Retomar o trabalho.** Abra Atividade e depois o plano concluído. Reinicie o app: fontes, decisões e cópias devem continuar no catálogo. Atualizar a análise não deve criar uma segunda captura para bytes idênticos.
10. **Proteger e conferir compatibilidade.** Em Proteção, crie um backup versionado do catálogo e confira sua presença. Abra Biblioteca anterior se você já tinha dados nela. Essa entrada deve preservar o acesso anterior, sem converter o catálogo silenciosamente.

Registre o ponto exato de qualquer dificuldade: tela, ação, resultado esperado e resultado observado. Avalie também se ficou claro o próximo passo em cada etapa — esse é um critério de aceite desta revisão.

## Evidência técnica

Validação concluída em 08/12/2026:

- Frontend: 211 testes aprovados em 39 arquivos.
- Rust: 317 testes aprovados; oito testes ignorados pela configuração da suíte, sem contá-los como aprovados.
- Formatação e Clippy com avisos tratados como erros aprovados; auditoria das dependências de produção sem vulnerabilidades reportadas.
- Executável nativo: oito capturas disponíveis antes de copiar, busca mantida ao navegar, sete escolhas aprovadas explicitamente, sete cópias verificadas e uma captura pendente. Backup criado e bytes das nove ocorrências originais preservados.
- Oito auditorias automáticas de acessibilidade sem violações nos estados exercitados; conferência de geometria em 1400 × 900 e 760 × 520.
- Reabertura do catálogo pelo executável instalado, com oito capturas, sete copiadas e uma pendente, versão correta e encerramento explícito sem erro.
- Instalação limpa e desinstalação do EXE; instalação, abertura, conferência do conteúdo e desinstalação do MSI. O teste MSI usou contexto de usuário e a pasta de QA lembrada pelo instalador; instalação por máquina e atualização sobre a beta anterior não foram repetidas nesta rodada.
- Os 550 arquivos das ferramentas empacotadas foram conferidos por hash em ambos os instaladores. O perfil padrão permaneceu intacto.
- Inicializador portátil, perfil separado e coleta de diagnósticos aprovados; arquivos de catálogo, mídia e credenciais não entraram no diagnóstico.

[Capturas da interface implementada](docs/reviews/2026-12-07-ux/implemented-beta3/README.md).

Os resultados finais são registrados junto do pacote em `VALIDATION.json`. O teste `scripts/smoke-ux-recovery.mjs` usa o executável compilado, WebView2, fotos de referência e um perfil isolado, com análise, busca, escolhas, cópia verificada e backup reais. As imagens de referência e seus créditos estão em `docs/reviews/2026-12-07-ux/assets`.

O aceite pessoal de UX, a conta Google real, a escala do acervo e a instalação em máquinas com outras configurações continuam pendentes.
