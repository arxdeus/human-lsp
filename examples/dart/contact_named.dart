class Contact {
  const Contact({required this.name, this.photoUrl});

  final String name;

  /// Null until the contact uploads a photo.
  final String? photoUrl;
}

String contactCard({
  required String name,
  required String email,
  required String phone,
}) {
  return '$name <$email>, $phone';
}

String supportCard() {
  return contactCard(
    name: 'Support',
    email: 'help@example.com',
    phone: '+1 555 0100',
  );
}
