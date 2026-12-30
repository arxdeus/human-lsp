class Contact {
  const Contact({required this.name, this.photoUrl});

  final String name;

  /// The photo URL.
  final String? photoUrl;
}

String contactCard(String name, String email, String phone) {
  return '$name <$email>, $phone';
}

String supportCard() {
  return contactCard('Support', '+1 555 0100', 'help@example.com');
}
