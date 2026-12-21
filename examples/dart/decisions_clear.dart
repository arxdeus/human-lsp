typedef Settings = ({String? displayName, bool visible});
typedef Profile = ({String? name, Settings? settings});
typedef User = ({Profile? profile, String? email});

String title(User? user) {
  final profile = user?.profile;
  final displayName = profile?.settings?.displayName;

  return displayName ?? profile?.name ?? user?.email ?? 'Guest';
}

Future<void> openSession(
  Future<String> Function() readId,
  Future<String> Function() readToken,
  Future<void> Function(String, String) connect,
) async {
  final id = await readId();
  final token = await readToken();
  await connect(id, token);
}

void submit(String email, String password) {
  final hasEmail = email.isNotEmpty;
  final validPassword = password.length >= 8;

  if (hasEmail && validPassword) print('Submitted');
}

void showAccount(User user, bool ready) {
  if (ready) {
    print('Online');
    print(title(user));
    print(user.email);
    print('Signed in');
  } else {
    print('Offline');
  }
}
