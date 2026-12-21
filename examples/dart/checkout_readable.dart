enum CheckoutStatus {
  emptyCart,
  missingShippingAddress,
  invalidDiscount,
  invalidItem,
  accepted,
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

class CheckoutResult {
  const CheckoutResult(
    this.status, {
    this.subtotalCents = 0,
    this.discountCents = 0,
    this.shippingCents = 0,
    this.totalCents = 0,
  });

  final CheckoutStatus status;
  final int subtotalCents;
  final int discountCents;
  final int shippingCents;
  final int totalCents;
}

CheckoutResult checkoutOrder(CheckoutOrder order) {
  if (order.items.isEmpty) {
    return const CheckoutResult(CheckoutStatus.emptyCart);
  }
  if (!order.hasShippingAddress) {
    return const CheckoutResult(CheckoutStatus.missingShippingAddress);
  }
  if (order.discountPercent < 0 || order.discountPercent > 100) {
    return const CheckoutResult(CheckoutStatus.invalidDiscount);
  }

  var subtotal = 0;
  for (final item in order.items) {
    if (item.sku.trim().isEmpty ||
        item.quantity <= 0 ||
        item.unitPriceCents < 0) {
      return const CheckoutResult(CheckoutStatus.invalidItem);
    }
    subtotal += item.quantity * item.unitPriceCents;
  }

  final discount = subtotal * order.discountPercent ~/ 100;
  final shipping = subtotal >= 5000 ? 0 : 499;
  return CheckoutResult(
    CheckoutStatus.accepted,
    subtotalCents: subtotal,
    discountCents: discount,
    shippingCents: shipping,
    totalCents: subtotal - discount + shipping,
  );
}
