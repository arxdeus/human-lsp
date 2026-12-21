sealed class CheckoutResult {
  const CheckoutResult();
}

enum CheckoutFailure implements CheckoutResult {
  emptyCart,
  missingShippingAddress,
  invalidDiscount,
  invalidItem,
}

class CheckoutItem {
  const CheckoutItem({
    required this.sku,
    required this.quantity,
    required this.unitPriceCents,
  });

  final String sku;
  final int quantity;
  final int unitPriceCents;
}

class CheckoutOrder {
  const CheckoutOrder({
    required this.items,
    this.hasShippingAddress = true,
    this.discountPercent = 0,
  });

  final List<CheckoutItem> items;
  final bool hasShippingAddress;
  final int discountPercent;
}

final class CheckoutSuccess extends CheckoutResult {
  const CheckoutSuccess({
    required this.subtotalCents,
    required this.discountCents,
    required this.shippingCents,
    required this.totalCents,
  });

  final int subtotalCents;
  final int discountCents;
  final int shippingCents;
  final int totalCents;
}

CheckoutResult checkoutOrder(CheckoutOrder order) => switch (order) {
  CheckoutOrder(:final items) when items.isEmpty => CheckoutFailure.emptyCart,
  CheckoutOrder(hasShippingAddress: false) =>
    CheckoutFailure.missingShippingAddress,
  CheckoutOrder(discountPercent: < 0 || > 100) =>
    CheckoutFailure.invalidDiscount,
  _ => _priceCart(order.items, order.discountPercent),
};

CheckoutResult _priceCart(List<CheckoutItem> items, int discountPercent) {
  var subtotal = 0;
  for (final item in items) {
    if (!_isValidItem(item)) return CheckoutFailure.invalidItem;
    subtotal += item.quantity * item.unitPriceCents;
  }

  final discount = subtotal * discountPercent ~/ 100;
  final shipping = subtotal >= 5000 ? 0 : 499;
  return CheckoutSuccess(
    subtotalCents: subtotal,
    discountCents: discount,
    shippingCents: shipping,
    totalCents: subtotal - discount + shipping,
  );
}

bool _isValidItem(CheckoutItem item) =>
    item.sku.trim().isNotEmpty && item.quantity > 0 && item.unitPriceCents >= 0;
