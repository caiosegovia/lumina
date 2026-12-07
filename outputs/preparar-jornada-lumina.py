from pathlib import Path

directory = Path(__file__).resolve().parent
target = directory / 'jornada-lumina.html'
text = target.read_text(encoding='utf-8')
# Reuse reference-image data already present in the earlier conversation mockup.
import re
previous = (directory / 'direcao-visual-lumina.html').read_text(encoding='utf-8')
references = list(dict.fromkeys(re.findall(r'data:image/jpeg;base64,[A-Za-z0-9+/=]+', previous)))
if len(references) != 2:
    raise RuntimeError(f'Expected two existing reference photographs, got {len(references)}')
for marker, reference in zip(('FOREST_IMAGE', 'BIRD_IMAGE'), references):
    text = text.replace(marker, reference)
target.write_text(text, encoding='utf-8')
print(f'Prepared {target.name}: {target.stat().st_size} bytes')
