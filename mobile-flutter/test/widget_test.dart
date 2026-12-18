import 'package:flutter_test/flutter_test.dart';
import 'package:caninevision_app/main.dart';

void main() {
  testWidgets('CanineVision renders AuthScreen on launch', (WidgetTester tester) async {
    await tester.pumpWidget(const CanineVisionApp());

    expect(find.text('CanineVision'), findsOneWidget);
    expect(find.text('Sign In'), findsOneWidget);
  });
}
