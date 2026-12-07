from pathlib import Path
import re

folder = Path(__file__).resolve().parent
target = folder / 'panorama-fontes-lumina.html'
text = target.read_text(encoding='utf-8')
if 'FOREST_IMAGE' in text:
    source = (folder / 'jornada-lumina.html').read_text(encoding='utf-8')
    match = re.search(r'data:image/jpeg;base64,[A-Za-z0-9+/=]+', source)
    if not match:
        raise RuntimeError('Imagem de referência ausente')
    target.write_text(text.replace('FOREST_IMAGE', match.group()), encoding='utf-8')
print('Referência local preparada, sem acesso a mídias pessoais.')
