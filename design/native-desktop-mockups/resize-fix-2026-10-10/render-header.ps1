Add-Type -AssemblyName System.Drawing
$canvas = New-Object System.Drawing.Bitmap 1180,410
$graphics = [System.Drawing.Graphics]::FromImage($canvas)
$graphics.Clear([System.Drawing.ColorTranslator]::FromHtml('#f5f7ef'))
$graphics.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::AntiAliasGridFit
$ink = New-Object System.Drawing.SolidBrush ([System.Drawing.ColorTranslator]::FromHtml('#203039'))
$weak = New-Object System.Drawing.SolidBrush ([System.Drawing.ColorTranslator]::FromHtml('#697e80'))
$accent = New-Object System.Drawing.SolidBrush ([System.Drawing.ColorTranslator]::FromHtml('#57751f'))
$white = [System.Drawing.Brushes]::White
$title = New-Object System.Drawing.Font 'Segoe UI',20
$body = New-Object System.Drawing.Font 'Segoe UI',11
$caption = New-Object System.Drawing.Font 'Segoe UI',9
$graphics.DrawString('PROPOSITION CIBLÉE · ACCUEIL · largeur utile 500 points', $caption,$weak,24,14)
$graphics.DrawString('Espace de production des agents', $title,$ink,(New-Object System.Drawing.RectangleF 24,40,500,60))
$graphics.DrawString('Prépare les plans, garde le contexte projet visible et retrouve chaque module de production.', $body,$weak,(New-Object System.Drawing.RectangleF 24,107,500,50))
$graphics.FillRectangle($accent,24,164,196,42)
$graphics.DrawString('＋  Créer un plan agent',$body,$white,38,176)
$graphics.DrawString('PROPOSITION CIBLÉE · ACCUEIL · largeur utile 1100 points', $caption,$weak,24,245)
$graphics.DrawString('Espace de production des agents',$title,$ink,24,272)
$graphics.DrawString('Prépare les plans, garde le contexte projet visible et retrouve chaque module de production.',$body,$weak,24,318)
$graphics.FillRectangle($accent,928,272,196,42)
$graphics.DrawString('＋  Créer un plan agent',$body,$white,942,284)
$canvas.Save((Join-Path $PSScriptRoot 'header-proposal.png'),[System.Drawing.Imaging.ImageFormat]::Png)
$graphics.Dispose()
$canvas.Dispose()
$ink.Dispose(); $weak.Dispose(); $accent.Dispose(); $title.Dispose(); $body.Dispose(); $caption.Dispose()
