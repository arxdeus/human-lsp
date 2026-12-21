void transferFour(int Function() read, void Function(int) write) {
  final first = read();
  write(first);
  final second = read();
  write(second);
  final third = read();
  write(third);
  final fourth = read();
  write(fourth);
}

int rangeWidth(int Function() read) {
  final low = read(), high = read();
  return high - low;
}
