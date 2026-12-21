Future<String> renderReceipt(
  Future<String> Function() readOrderId,
  Future<String> Function(String) loadReceipt,
  Future<void> Function() closeSession,
) async {
  try {
    return await loadReceipt(await readOrderId()).then((text) => text.trim());
  } finally {
    await closeSession();
  }
}
