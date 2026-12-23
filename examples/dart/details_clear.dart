typedef Insets = ({double left, double top, double right, double bottom});

Insets scale(Insets source, double factor) {
  return (
    left: source.left * factor,
    top: source.top * factor,
    right: source.right * factor,
    bottom: source.bottom * factor,
  );
}

bool canOpen({required bool isGuest, required bool hasAccess}) {
  return !isGuest && hasAccess;
}
