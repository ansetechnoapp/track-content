from PIL import Image, ImageDraw, ImageFont
from pathlib import Path

root = Path(__file__).parent
image = Image.open(root / 'baseline-user-browser-1280x820.png').convert('RGB')
assert image.size == (1280, 820), image.size
layer = Image.new('RGBA', image.size, (0, 0, 0, 0))
draw = ImageDraw.Draw(layer)
regular = ImageFont.truetype(r'C:\Windows\Fonts\segoeui.ttf', 12)
small = ImageFont.truetype(r'C:\Windows\Fonts\segoeui.ttf', 10)
strong = ImageFont.truetype(r'C:\Windows\Fonts\segoeuib.ttf', 10)

# Rebuild the rail below the open selector because the menu is in the layout flow.
rail_bg = (241, 236, 229, 255)
draw.rectangle((0, 177, 219, 470), fill=rail_bg)
draw.line((220, 177, 220, 470), fill=(222, 214, 206, 255), width=1)

# The menu stays inside the 220 px rail; the adjacent native CEF page remains visible.
x, y, w, h = 15, 178, 190, 106
draw.rounded_rectangle((x + 1, y + 3, x + w + 1, y + h + 3), radius=8, fill=(30, 22, 33, 34))
draw.rounded_rectangle((x, y, x + w, y + h), radius=8, fill=(255, 255, 255, 255), outline=(218, 211, 202, 255), width=1)

# Selected session row with the existing rename action.
draw.rounded_rectangle((x + 6, y + 6, x + w - 6, y + 35), radius=5, fill=(247, 243, 247, 255))
draw.ellipse((x + 13, y + 17, x + 21, y + 25), fill=(157, 205, 106, 255))
draw.text((x + 28, y + 12), 'Personnel', font=regular, fill=(48, 37, 53, 255))
draw.rounded_rectangle((x + w - 72, y + 9, x + w - 10, y + 32), radius=5, fill=(255, 255, 255, 255), outline=(220, 213, 222, 255), width=1)
draw.text((x + w - 65, y + 14), 'Renommer', font=small, fill=(89, 75, 94, 255))

# Synthetic second session, as used by the existing multi-session fixture.
draw.ellipse((x + 13, y + 48, x + 21, y + 56), fill=(117, 157, 207, 255))
draw.text((x + 28, y + 43), 'Travail', font=regular, fill=(48, 37, 53, 255))
draw.line((x + 7, y + 69, x + w - 7, y + 69), fill=(235, 230, 234, 255), width=1)
draw.text((x + 13, y + 78), '+ Nouvelle session', font=strong, fill=(93, 73, 101, 255))

# Existing tab header and two browser pages move down rather than being covered.
draw.text((15, 298), 'ONGLETS', font=strong, fill=(111, 92, 118, 255))
draw.rounded_rectangle((147, 291, 172, 311), radius=9, fill=(231, 225, 218, 255))
draw.text((153, 295), '02', font=small, fill=(115, 107, 111, 255))
draw.rounded_rectangle((180, 287, 206, 313), radius=7, fill=(255, 255, 255, 255), outline=(220, 213, 202, 255), width=1)
draw.text((188, 292), '+', font=regular, fill=(48, 37, 53, 255))

# Active tab retains its selected state and actions.
draw.rounded_rectangle((13, 326, 208, 364), radius=7, fill=(48, 34, 53, 255))
draw.rounded_rectangle((13, 335, 16, 355), radius=2, fill=(239, 120, 98, 255))
draw.ellipse((23, 335, 41, 353), fill=(83, 68, 91, 255))
draw.ellipse((37, 348, 46, 357), fill=(157, 205, 106, 255))
draw.ellipse((39, 350, 44, 355), fill=(48, 34, 53, 255))
draw.text((49, 338), 'Google', font=strong, fill=(255, 255, 255, 255))
draw.text((169, 337), '…', font=regular, fill=(255, 255, 255, 255))
draw.rounded_rectangle((185, 334, 201, 356), radius=5, fill=(67, 48, 72, 255))
draw.text((189, 337), '×', font=regular, fill=(255, 255, 255, 255))

# Inactive page row remains visible below the active page.
draw.ellipse((23, 377, 41, 395), fill=(235, 227, 238, 255))
draw.ellipse((37, 390, 46, 399), fill=(157, 205, 106, 255))
draw.ellipse((39, 392, 44, 397), fill=(48, 34, 53, 255))
draw.text((49, 380), 'Google', font=regular, fill=(48, 37, 53, 255))

Image.alpha_composite(image.convert('RGBA'), layer).convert('RGB').save(root / 'proposal-session-menu-browser-visible-1280x820.png', quality=95)
