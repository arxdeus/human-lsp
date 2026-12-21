import 'dart:io';

// Copy a receipt, then report the number of bytes written.
Future<void> copyReceipt(File source, File destination) {
  return source.readAsBytes().then((bytes) {
    return destination.writeAsBytes(bytes).then((writtenFile) {
      return writtenFile.length().then((byteCount) {
        stdout.writeln('Copied $byteCount bytes');
      });
    });
  });
}
