void transferFour(int Function() read, void Function(int) write) {
  for (var index = 0; index < 4; index++) {
    final value = read();
    write(value);
  }
}

int rangeWidth(int Function() read) {
  final low = read();
  final high = read();
  return high - low;
}
