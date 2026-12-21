String shippingStatus({
  required bool addressVerified,
  required bool paymentCaptured,
  required int requested,
  required int inStock,
}) {
  if (!addressVerified) return 'verify address';
  if (!paymentCaptured) return 'awaiting payment';
  if (requested <= 0) return 'invalid quantity';
  if (requested > inStock) return 'insufficient stock';

  return 'ready to ship';
}
