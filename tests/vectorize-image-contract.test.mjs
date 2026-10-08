import test from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFile } from "node:fs/promises";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));
const serverPath = path.join(root, "tools", "speech-removal-server.mjs");
const capcutImagePath = path.join(root, "tools", "capcut-track-export-service.mjs");
const pipelinePath = path.join(root, "tools", "vectorize_pipeline.py");
const limits = {
  VECTORIZE_IMAGE_MAX_BYTES: 10 * 1024 * 1024,
  VECTORIZE_IMAGE_MAX_SIDE: 8_000,
  VECTORIZE_IMAGE_MAX_PIXELS: 24_000_000,
  VECTORIZE_IMAGE_LIMIT_MESSAGE: "Limites Vectorize : 10 Mio, 8 000 px par côté et 24 millions de pixels maximum.",
};

function pngHeader(width, height, length = 24) {
  const bytes = Buffer.alloc(length);
  Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]).copy(bytes, 0);
  bytes.writeUInt32BE(13, 8);
  bytes.write("IHDR", 12, "ascii");
  bytes.writeUInt32BE(width, 16);
  bytes.writeUInt32BE(height, 20);
  return bytes;
}

function jpegSof(width, height) {
  const bytes = Buffer.alloc(12);
  bytes.set([0xff, 0xd8, 0xff, 0xc0, 0x00, 0x08, 0x08]);
  bytes.writeUInt16BE(height, 7);
  bytes.writeUInt16BE(width, 9);
  bytes[11] = 3;
  return bytes;
}

function webpVp8x(width, height) {
  const bytes = Buffer.alloc(30);
  bytes.write("RIFF", 0, "ascii");
  bytes.writeUInt32LE(22, 4);
  bytes.write("WEBPVP8X", 8, "ascii");
  bytes.writeUInt32LE(10, 16);
  const widthMinusOne = width - 1;
  const heightMinusOne = height - 1;
  bytes[24] = widthMinusOne & 0xff;
  bytes[25] = (widthMinusOne >>> 8) & 0xff;
  bytes[26] = (widthMinusOne >>> 16) & 0xff;
  bytes[27] = heightMinusOne & 0xff;
  bytes[28] = (heightMinusOne >>> 8) & 0xff;
  bytes[29] = (heightMinusOne >>> 16) & 0xff;
  return bytes;
}

function loadServerInspector(source) {
  const start = source.indexOf("function inspectVectorizeImageBytes(");
  const end = source.indexOf("// --- Fin du contrat d'entrée image Vectorize", start);
  assert.ok(start >= 0 && end > start, "le validateur pur d’ingestion doit rester dans le bloc identifié");
  const context = vm.createContext({ Buffer, ...limits });
  vm.runInContext(source.slice(start, end), context, { filename: "speech-removal-server-image-contract" });
  return context.inspectVectorizeImageBytes;
}

test("l’ingestion serveur applique les mêmes limites et reconnaît les en-têtes PNG/JPEG/WebP", async () => {
  const server = await readFile(serverPath, "utf8");
  const capcutImageService = await readFile(capcutImagePath, "utf8");
  const inspect = loadServerInspector(server);

  assert.deepEqual({ ...inspect(pngHeader(8000, 3000), "image/png") }, {
    ok: true, width: 8000, height: 3000, bytes: 24, mimeType: "image/png",
  });
  assert.equal(inspect(jpegSof(320, 240), "image/jpeg").ok, true);
  assert.equal(inspect(webpVp8x(640, 480), "image/webp").ok, true);

  const tooWide = inspect(pngHeader(8001, 1), "image/png");
  assert.equal(tooWide.status, 413);
  assert.match(tooWide.error, /8 000 px par côté/);
  const tooManyPixels = inspect(pngHeader(6000, 4001), "image/png");
  assert.equal(tooManyPixels.status, 413);
  assert.match(tooManyPixels.error, /24 millions de pixels/);
  assert.equal(inspect(pngHeader(1, 1, limits.VECTORIZE_IMAGE_MAX_BYTES + 1), "image/png").status, 413);
  assert.match(inspect(pngHeader(1, 1), "image/jpeg").error, /MIME annoncé ne correspond pas/);
  assert.match(inspect(Buffer.from("not an image"), "image/png").error, /contenu de l’image est invalide/);
  assert.match(server, /const imageInspection = inspectVectorizeImageBytes\(bytes, mimeType\)/);
  assert.match(server, /if \(!imageInspection\.ok\) throw new HttpError\(imageInspection\.error, imageInspection\.status\)/);
  assert.match(capcutImageService, /info = await stat\(image\.path\)/u);
  assert.match(capcutImageService, /if \(info\.size > MAX_VECTORIZE_IMAGE_BYTES\) throw capcutImageError\("VECTORIZE_IMAGE_TOO_LARGE"/u);
  assert.match(server, /error\?\.code === "VECTORIZE_IMAGE_TOO_LARGE"/u);
  assert.doesNotMatch(server, /trop volumineuse|10\\s\*Mo maximum/u);
});

test("le pipeline refuse poids et dimensions avant l’analyse couleur, sans VTracer", async () => {
  const pythonCheck = String.raw`
import importlib.util, io, pathlib, struct, sys, tempfile, types, zlib
stub = types.ModuleType("vtracer")
stub.convert_image_to_svg_py = lambda *args, **kwargs: (_ for _ in ()).throw(AssertionError("VTracer ne doit pas être appelé"))
sys.modules["vtracer"] = stub
spec = importlib.util.spec_from_file_location("vectorize_pipeline_under_test", sys.argv[1])
pipeline = importlib.util.module_from_spec(spec)
spec.loader.exec_module(pipeline)
assert pipeline.validate_image_dimensions(8000, 3000) == ""
assert pipeline.validate_image_dimensions(6000, 4000) == ""
assert "8 000 px par côté" in pipeline.validate_image_dimensions(8001, 1)
assert "24 millions de pixels" in pipeline.validate_image_dimensions(6000, 4001)
with tempfile.TemporaryDirectory() as directory:
    root = pathlib.Path(directory)
    from PIL import Image
    buffer = io.BytesIO()
    Image.new("RGB", (1, 1), (12, 34, 56)).save(buffer, format="PNG")
    tiny_png = buffer.getvalue()
    # PNG valide dont seul l'en-tête est modifié : les limites doivent bloquer avant verify().
    def oversized_png(name, width, height):
        header = bytearray(tiny_png)
        struct.pack_into(">II", header, 16, width, height)
        struct.pack_into(">I", header, 29, zlib.crc32(header[12:29]) & 0xffffffff)
        path = root / name
        path.write_bytes(header)
        return path
    for name, width, height in (("wide.png", 8001, 1), ("pixels.png", 6000, 4001)):
        try:
            pipeline.validate_image_input(oversized_png(name, width, height))
        except pipeline.ImageInputError as error:
            assert "Limites Vectorize" in str(error), str(error)
        else:
            raise AssertionError("une image hors limites doit être rejetée")
    oversized_file = root / "too-heavy.png"
    with oversized_file.open("wb") as image_file:
        image_file.write(b"\x89PNG\r\n\x1a\n")
        image_file.truncate(pipeline.MAX_IMAGE_BYTES + 1)
    try:
        pipeline.validate_image_input(oversized_file)
    except pipeline.ImageInputError as error:
        assert "10 Mio" in str(error), str(error)
    else:
        raise AssertionError("un fichier au-dessus de 10 Mio doit être rejeté")
    valid_path = root / "valid.png"
    valid_path.write_bytes(tiny_png)
    assert pipeline.validate_image_input(valid_path)["format"] == "PNG"
source = pathlib.Path(sys.argv[2]).read_text(encoding="utf-8")
assert source.index("source_image = validate_image_input(image_path)") < source.index("colors = analyze_colors(image_path)")
print("Python input contract OK")
`;
  const output = execFileSync("python", ["-c", pythonCheck, pipelinePath, pipelinePath], {
    cwd: root, encoding: "utf8", timeout: 10_000, windowsHide: true,
  });
  assert.match(output, /Python input contract OK/);
});
