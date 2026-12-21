typedef Settings = ({String? displayName, bool visible});
typedef Profile = ({String? name, Settings? settings});
typedef User = ({Profile? profile, String? email});

String title(User? user) {
  return user?.profile?.settings?.displayName ??
      user?.profile?.name ??
      user?.email ??
      'Guest';
}

Future<void> openSession(
  Future<String> Function() readId,
  Future<String> Function() readToken,
  Future<void> Function(String, String) connect,
) async {
  await connect(await readId(), await readToken());
}

void submit(String email, String password) {
  var canSubmit = true;
  if (email.isEmpty) canSubmit = false;
  if (password.length < 8) canSubmit = false;
  if (canSubmit) print('Submitted');
}

void showAccount(User user, bool ready) {
  if (!ready) {
    print('Offline');
  } else {
    print('Online');
    print(title(user));
    print(user.email);
    print('Signed in');
  }
}
