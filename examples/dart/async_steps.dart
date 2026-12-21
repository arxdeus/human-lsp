Future<String> renderReceipt(
  Future<String> Function() readOrderId,
  Future<String> Function(String) loadReceipt,
  Future<void> Function() closeSession,
) async {
  try {
    final orderId = await readOrderId();
    final receipt = await loadReceipt(orderId);
    return receipt.trim();
  } finally {
    await closeSession();
  }
}
