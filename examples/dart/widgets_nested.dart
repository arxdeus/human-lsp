import 'package:flutter/widgets.dart';

Widget buildNotice(String message) {
  return Center(
    child: Padding(
      padding: const EdgeInsets.all(16),
      child: DecoratedBox(
        decoration: const BoxDecoration(color: Color(0xFFE0E0E0)),
        child: SizedBox(
          width: 240,
          child: Align(alignment: Alignment.centerLeft, child: Text(message)),
        ),
      ),
    ),
  );
}
