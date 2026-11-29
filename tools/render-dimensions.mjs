const PREVIEW_SHORT_SIDE_PX = 360;
const WORKING_PREVIEW_MIN_SHORT_SIDE_PX = 144;
const MAX_SOURCE_SIDE_PX = 8192;
const MAX_ENCODED_SIDE_PX = 3840;

export function validateRenderSourceDimensions(width, height) {
  if (!Number.isSafeInteger(width) || !Number.isSafeInteger(height)
    || width < 1 || height < 1
    || width > MAX_SOURCE_SIDE_PX || height > MAX_SOURCE_SIDE_PX) {
    throw new Error("Les dimensions logiques source doivent être des entiers entre 1 et 8192 px.");
  }
  return { width, height };
}

export function validateEncodedDimensions(width, height) {
  if (!Number.isSafeInteger(width) || !Number.isSafeInteger(height)
    || width < 2 || height < 2
    || width > MAX_ENCODED_SIDE_PX || height > MAX_ENCODED_SIDE_PX
    || width % 2 !== 0 || height % 2 !== 0) {
    throw new Error("Les dimensions encodées doivent être paires et comprises entre 2 et 3840 px.");
  }
  return { width, height };
}

export function validateRenderedDimensions(
  actualWidth,
  actualHeight,
  expectedWidth,
  expectedHeight,
  isPreview,
  maxShortSidePx = PREVIEW_SHORT_SIDE_PX,
) {
  validateEncodedDimensions(actualWidth, actualHeight);
  validateEncodedDimensions(expectedWidth, expectedHeight);
  if (actualWidth !== expectedWidth || actualHeight !== expectedHeight) {
    throw new Error("Le flux encodé ne correspond pas aux dimensions préparées.");
  }
  if (isPreview && Math.min(actualWidth, actualHeight) > maxShortSidePx) {
    throw new Error(`Le petit côté de l’aperçu dépasse ${maxShortSidePx} px.`);
  }
  return true;
}

/**
 * Calculate pixel dimensions for local renders. Preview scaling is uniform,
 * never enlarges either source side, and rounds the scaled size to even pixels.
 */
export function renderOutputDimensions(
  width,
  height,
  isPreview,
  { maxShortSidePx = PREVIEW_SHORT_SIDE_PX, allowWorkingTiers = false } = {},
) {
  validateRenderSourceDimensions(width, height);
  if (!isPreview) {
    validateEncodedDimensions(width, height);
    return { width, height, scale: 1 };
  }
  if (width < 2 || height < 2) {
    throw new Error("Une source de preview doit avoir au moins 2 px par côté pour produire une image encodable.");
  }
  const minShortSide = allowWorkingTiers ? WORKING_PREVIEW_MIN_SHORT_SIDE_PX : PREVIEW_SHORT_SIDE_PX;
  if (!Number.isInteger(maxShortSidePx) || maxShortSidePx < minShortSide || maxShortSidePx > 540) {
    throw new Error(
      allowWorkingTiers
        ? "La limite du petit côté de l’aperçu de travail doit rester comprise entre 144 et 540 px."
        : "La limite du petit côté de l’aperçu doit rester comprise entre 360 et 540 px.",
    );
  }
  const scale = Math.min(
    1,
    maxShortSidePx / Math.min(width, height),
    MAX_ENCODED_SIDE_PX / Math.max(width, height),
  );
  const scaledWidth = width * scale;
  const scaledHeight = height * scale;
  if (scaledWidth < 2 || scaledHeight < 2) {
    throw new Error("L’aperçu ne peut pas respecter le ratio source tout en gardant au moins 2 px par côté.");
  }
  const evenNearestWithoutUpscale = (value, source) => {
    const nearest = Math.round(value / 2) * 2;
    return Math.min(Math.floor(source / 2) * 2, Math.max(2, nearest));
  };
  const outputWidth = evenNearestWithoutUpscale(scaledWidth, width);
  const outputHeight = evenNearestWithoutUpscale(scaledHeight, height);
  validateEncodedDimensions(outputWidth, outputHeight);
  return {
    width: outputWidth,
    height: outputHeight,
    scale: Math.min(outputWidth / width, outputHeight / height),
  };
}
