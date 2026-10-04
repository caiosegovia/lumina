# Roteiro de homologação — Lumina 0.30.0-beta.1

Use uma biblioteca de homologação e mantenha intactas as cópias originais nas fontes. Não execute o primeiro teste sobre sua única cópia. A comparação de insights é somente leitura; não deve iniciar proteção, importação ou gravação EXIF.

## 1. Janela, tema e legibilidade

1. Abra em claro e escuro, feche/reabra e confirme que a escolha fica salva.
2. Selecione **Seguir tema do Windows**, altere Aparência do Windows com o Lumina aberto e confirme que acompanha sem reiniciar.
3. Redimensione a janela entre 1400 × 900 e o mínimo de 760 × 520. Use escala Windows 125%/150% se disponível.
4. Passe por Visão geral, Biblioteca, Descobrir, Revisão, Fontes, Duplicatas, Álbuns, Atividade e Proteção. Confira botões/campos em repouso, hover, selecionados, desabilitados e com foco de teclado: não deve haver texto invisível, corte ou rolagem horizontal da janela.
5. Ative um tema de contraste do Windows (High Contrast Black e White se possível). Confira botões, links, seleção, foco, formulários, pills, modais e overlays. Desative/reative tema claro para checar o retorno normal.
6. Opcional: confira `prefers-reduced-motion` e navegação sem mouse; animações não devem impedir a operação.

## 2. Insights comparativos

1. Na Visão geral, gere uma amostra e uma análise completa de um ano. Verifique que só começam depois do clique e mostrem escopo, cobertura, confiança e cache/tempo.
2. Selecione um ano A e compare com um ano B diferente; repita escolhendo um mês para ambos os anos.
3. Compare amostra e completo: a amostra deve identificá-lo claramente e dar cobertura; diferenças não devem ser chamadas de melhora/piora automaticamente.
4. Confira total catalogado, proporções sem réplica, revisão e GPS, equipamento mais frequente. A comparação precisa dizer explicitamente que é B − A e separar proporção de contagem.
5. Enquanto executa, cancele. Não deve aparecer um resultado parcial como concluído; rode novamente e confirme funcionamento/cache.
6. Altere o ano/mês depois de uma análise e confirme que o resultado anterior é limpo para evitar confusão entre escopo exibido e relatório.

## 3. Regressão homologada

- Busca: buscar por nome, equipamento, tags/álbuns/lugar; Enter e botão; filtros removíveis; vazio; limpeza; lista/grade; abrir/fechar inspetor e reabrir Explorer.
- Atividades: estado dos jobs, atualização manual, andamento e término; confirmar que os jobs não reaparecem como execução presa após conclusão.
- Duplicatas: expandir grupo, conferir pills/ocorrências e decisões; confirmar que nenhuma ação apaga originais.
- Setup/caminhos, nova importação, proteção verificada, data de captura, preview foto/vídeo/zoom, tags, lugares, Descobrir e tela cheia.
- Confirme que fontes não são alteradas; que datas EXIF originais não são regravadas e que abrir no Explorer seleciona o item correto.

## 4. Registro de resultado

Para cada item: `aprovado`, `reprovado` ou `não testado`; anote build/Windows/escala e anexe screenshots ou diagnósticos em caso de problema. Não misture falha visual, falha do comando e resultado do catálogo no mesmo relato; diga seção, ação, estado do tema e tamanho da janela.
