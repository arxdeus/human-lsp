class Cart {
  int _total = 0;

  int update(int subtotal, {int? deliveryFee, required int serviceFee}) {
    final total = _total = subtotal + (deliveryFee ?? 0 + serviceFee);
    return total;
  }

  String describe({required int count, required bool isGift}) {
    return 'Cart: ${count == 0 ? 'empty' : '$count items${isGift ? ' as a gift' : ''}'}, $_total';
  }
}
