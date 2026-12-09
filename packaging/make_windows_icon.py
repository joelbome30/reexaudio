"""Create the Windows icon from the desktop logo (requires Pillow)."""

from pathlib import Path

from PIL import Image, ImageDraw


HERE = Path(__file__).resolve().parent
size = 512
background = Image.new('RGBA', (size, size), (0, 0, 0, 0))
draw = ImageDraw.Draw(background)
draw.rounded_rectangle((0, 0, size - 1, size - 1), radius=72, fill='#F4F6F8')
logo = Image.open(HERE / 'reexaudio.png').convert('RGBA')
logo.thumbnail((448, 448), Image.Resampling.LANCZOS)
background.alpha_composite(logo, ((size - logo.width) // 2, (size - logo.height) // 2))
background.save(HERE / 'reexaudio.ico', format='ICO', sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
