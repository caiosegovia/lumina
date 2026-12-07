"""Prepara um caso de revisão isolado sem substituir o estado do panorama principal."""
from pathlib import Path
import json
import re

folder = Path(__file__).resolve().parent
source = (folder / 'panorama-fontes-lumina.html').read_text(encoding='utf-8-sig')
state = {
    'schema': 'lumina-panorama-v1',
    'analyzed': ['card', 'hd1', 'pc1'],
    'source': 'pc1', 'batch': 'simple',
    'keep': ['base'], 'seen': ['base'],
    'history': [
        'Cartão A: versão reduzida escolhida e copiada na simulação.',
        'HD 1: cópia idêntica ligada à mesma versão; decisão reaproveitada.',
        'PC · disco 1: nova edição encontrada; escolha anterior mantida.'
    ],
    'local': [[1, 649], [651, 10499]], 'localSpecial': ['base'],
    'approved': None, 'page': 0, 'theme': 'system', 'offline': []
}
replacement = 'const fresh=()=>(' + json.dumps(state, ensure_ascii=False) + ');'
result, count = re.subn(r'^const fresh=.*$', lambda _: replacement, source, count=1, flags=re.MULTILINE)
if count != 1:
    raise RuntimeError('Inicialização do cenário não encontrada')
result = result.replace(
    'Cenário fictício · 10 fontes cadastradas · nenhum acesso a discos ou contas',
    'Revisão de uma edição · cenário fictício separado · nenhum acesso a discos ou contas'
).replace(
    'Comece pelo Cartão A: abra o resultado de exemplo e monte seu primeiro plano.',
    'O PC trouxe uma edição. Comece pelo aviso “Nova edição encontrada” e clique em “Comparar versões”.'
)
(folder / 'revisao-nova-versao-lumina.html').write_text(result, encoding='utf-8')
print('Caso de revisão preparado; o estado do panorama principal permanece separado.')
