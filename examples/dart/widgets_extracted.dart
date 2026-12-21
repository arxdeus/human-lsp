import 'package:flutter/widgets.dart';

Widget buildNotice(String message) {
  return Center(child: _noticeSurface(message));
}

Widget _noticeSurface(String message) {
  return Padding(
    padding: const EdgeInsets.all(16),
    child: DecoratedBox(
      decoration: const BoxDecoration(color: Color(0xFFE0E0E0)),
      child: _noticeContent(message),
    ),
  );
}

Widget _noticeContent(String message) {
  return SizedBox(
    width: 240,
    child: Align(alignment: Alignment.centerLeft, child: Text(message)),
  );
}
