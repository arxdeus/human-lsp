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
  if (order.items.isNotEmpty) {
    if (order.hasShippingAddress) {
      final percent = order.discountPercent;
      if (percent >= 0 && percent <= 100) {
        var subtotal = 0;
        for (final item in order.items) {
          if (item.sku.trim().isNotEmpty &&
              item.quantity > 0 &&
              item.unitPriceCents >= 0) {
            subtotal += item.quantity * item.unitPriceCents;
          } else {
            return const CheckoutResult(CheckoutStatus.invalidItem);
          }
        }
        final discount = subtotal * percent ~/ 100, free = subtotal >= 5000;
        final shipping = free ? 0 : 499;
        return CheckoutResult(
          CheckoutStatus.accepted,
          subtotalCents: subtotal,
          discountCents: discount,
          shippingCents: shipping,
          totalCents: subtotal - discount + shipping,
        );
      }
      return const CheckoutResult(CheckoutStatus.invalidDiscount);
    }
    return const CheckoutResult(CheckoutStatus.missingShippingAddress);
  }
  return const CheckoutResult(CheckoutStatus.emptyCart);
}
