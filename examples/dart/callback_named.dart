import 'dart:io';

// Copy a receipt, then report the number of bytes written.
Future<void> copyReceipt(File source, File destination) {
  void reportCopy(int byteCount) {
    stdout.writeln('Copied $byteCount bytes');
  }

  Future<void> measureCopy(File writtenFile) {
    return writtenFile.length().then(reportCopy);
  }

  return source.readAsBytes().then(destination.writeAsBytes).then(measureCopy);
}
