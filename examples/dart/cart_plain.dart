class Cart {
  int _total = 0;

  int update(int subtotal, {int? deliveryFee, required int serviceFee}) {
    final delivery = deliveryFee ?? 0;
    _total = subtotal + delivery + serviceFee;
    return _total;
  }

  String describe({required int count, required bool isGift}) {
    final gift = isGift ? ' as a gift' : '';
    final contents = count == 0 ? 'empty' : '$count items$gift';
    return 'Cart: $contents, $_total';
  }
}
