from pathlib import Path
import base64

root = Path(__file__).resolve().parent
fragment = root / 'direcao-visual-lumina.html'
content = fragment.read_text(encoding='utf-8')
for token, filename in [
    ('__LUMINA_FOREST__', 'lumina-reference-forest.jpg'),
    ('__LUMINA_BIRD__', 'lumina-reference-bird.jpg'),
]:
    data = base64.b64encode((root / filename).read_bytes()).decode('ascii')
    content = content.replace(token, 'data:image/jpeg;base64,' + data)
fragment.write_text(content, encoding='utf-8')
print(f'Fragmento preparado: {fragment.stat().st_size:,} bytes')
