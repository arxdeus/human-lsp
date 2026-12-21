import 'checkout_nested.dart' as before;
import 'checkout_readable.dart' as after;

void main() {
  const cases = [
    (sku: '', quantity: 0, price: 0, address: false, discount: -1),
    (sku: 'tea', quantity: 2, price: 2000, address: false, discount: -1),
    (sku: 'tea', quantity: 2, price: 2000, address: true, discount: -1),
    (sku: ' ', quantity: 2, price: 2000, address: true, discount: 10),
    (sku: 'tea', quantity: 0, price: 2000, address: true, discount: 10),
    (sku: 'tea', quantity: 2, price: -1, address: true, discount: 10),
    (sku: 'tea', quantity: 2, price: 2000, address: true, discount: 10),
    (sku: 'tea', quantity: 2, price: 2500, address: true, discount: 10),
    (sku: 'tea', quantity: 2, price: 2500, address: true, discount: 100),
  ];
  for (final (index, input) in cases.indexed) {
    final old = before.checkoutOrder(
      before.CheckoutOrder(
        items: _beforeItems(input.sku, input.quantity, input.price),
        hasShippingAddress: input.address,
        discountPercent: input.discount,
      ),
    );
    final updated = after.checkoutOrder(
      after.CheckoutOrder(
        items: _afterItems(input.sku, input.quantity, input.price),
        hasShippingAddress: input.address,
        discountPercent: input.discount,
      ),
    );
    final oldValues = (
      old.status.name,
      old.subtotalCents,
      old.discountCents,
      old.shippingCents,
      old.totalCents,
    );
    final newValues = switch (updated) {
      after.CheckoutFailure(:final name) => (name, 0, 0, 0, 0),
      after.CheckoutSuccess(
        :final subtotalCents,
        :final discountCents,
        :final shippingCents,
        :final totalCents,
      ) =>
        ('accepted', subtotalCents, discountCents, shippingCents, totalCents),
    };
    if (oldValues != newValues) {
      throw StateError('Case $index: $oldValues != $newValues');
    }
    print(newValues);
  }
}

List<before.CheckoutItem> _beforeItems(String sku, int quantity, int price) {
  if (sku.isEmpty) return [];
  return [
    before.CheckoutItem(sku: sku, quantity: quantity, unitPriceCents: price),
  ];
}

List<after.CheckoutItem> _afterItems(String sku, int quantity, int price) {
  if (sku.isEmpty) return [];
  return [
    after.CheckoutItem(sku: sku, quantity: quantity, unitPriceCents: price),
  ];
}
