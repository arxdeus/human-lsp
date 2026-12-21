import 'async_compact.dart' as compact;
import 'async_steps.dart' as steps;

typedef Render = Future<String> Function(
  Future<String> Function() readOrderId,
  Future<String> Function(String) loadReceipt,
  Future<void> Function() closeSession,
);

Future<String> trace(Render render, String failure) async {
  final calls = <String>[];

  Future<void> step(String name) async {
    calls.add(name);
    await Future<void>.delayed(Duration.zero);
    if (failure == name) throw StateError(name);
    calls.add('$name.done');
  }

  Future<String> readOrderId() async {
    await step('id');
    return '42';
  }

  Future<String> loadReceipt(String id) async {
    await step('load:$id');
    return ' receipt ';
  }

  try {
    final text = await render(readOrderId, loadReceipt, () => step('close'));
    calls.add(text);
  } on StateError catch (error) {
    calls.add('error:${error.message}');
  }
  return calls.join(' ');
}

Future<void> main() async {
  for (final failure in ['', 'id', 'load:42', 'close']) {
    final before = await trace(compact.renderReceipt, failure);
    final after = await trace(steps.renderReceipt, failure);
    if (before != after) throw StateError('$before != $after');
    print(after);
  }
}
