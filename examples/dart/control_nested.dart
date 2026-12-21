String shippingStatus({
  required bool addressVerified,
  required bool paymentCaptured,
  required int requested,
  required int inStock,
}) {
  if (addressVerified) {
    if (paymentCaptured) {
      if (requested > 0) {
        if (requested <= inStock) {
          return 'ready to ship';
        }
        return 'insufficient stock';
      }
      return 'invalid quantity';
    }
    return 'awaiting payment';
  }
  return 'verify address';
}
