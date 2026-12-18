import 'package:flutter/material.dart';
import 'screens/auth_screen.dart';

void main() {
  runApp(const CanineVisionApp());
}

class CanineVisionApp extends StatelessWidget {
  const CanineVisionApp({super.key});

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'CanineVision',
      debugShowCheckedModeBanner: false,
      theme: ThemeData(
        colorSchemeSeed: Colors.teal,
        useMaterial3: true,
      ),
      home: const AuthScreen(),
    );
  }
}
